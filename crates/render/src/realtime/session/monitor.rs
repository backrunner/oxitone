//! Monitor device notifications and rebuild the output chain off the audio thread.
use super::*;

pub(super) fn spawn_monitor(
    shared: Arc<Shared>,
    config: RealtimeConfig,
    project_sample_rate: f64,
    block_size: usize,
    device_rx: Receiver<DeviceEvent>,
    device_tx: Sender<DeviceEvent>,
    simulated: bool,
) -> JoinHandle<()> {
    std::thread::Builder::new()
        .name("oxitone-device-monitor".into())
        .spawn(move || {
            let mut ctx = MonitorCtx {
                shared,
                config,
                project_sample_rate,
                block_size,
                device_rx,
                device_tx,
                simulated,
            };
            ctx.run();
        })
        .expect("failed to spawn device monitor")
}

struct MonitorCtx {
    shared: Arc<Shared>,
    config: RealtimeConfig,
    project_sample_rate: f64,
    block_size: usize,
    device_rx: Receiver<DeviceEvent>,
    device_tx: Sender<DeviceEvent>,
    simulated: bool,
}

impl MonitorCtx {
    fn run(&mut self) {
        while !self.shared.monitor_stop.load(Ordering::Relaxed) {
            while self.shared.retired.pop().is_some() {}
            match self.device_rx.recv_timeout(Duration::from_millis(100)) {
                Ok(event) => self.handle(event),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
            while let Ok(event) = self.device_rx.try_recv() {
                self.handle(event);
            }
        }
    }

    fn handle(&mut self, _event: DeviceEvent) {
        if self.simulated {
            return;
        }
        if self.config.device_change_policy == DeviceChangePolicy::Pause {
            self.shared.push_pending(DiagnosticEvent::new(
                event_codes::DEVICE_CHANGE,
                Severity::Warning,
                self.shared.mirror.load().1,
                "output device changed; transport paused (deviceChangePolicy: 'pause')",
            ));
            let _ = self.shared.send(WorkerMsg::Transport(TransportCmd::Pause));
            return;
        }
        self.rebuild();
    }

    /// Rebuild the whole output chain on this control thread (03 §低延迟
    /// 和设备: 所有重建都在控制线程完成，HAL callback 只读 atomic 状态).
    fn rebuild(&mut self) {
        self.shared.push_pending(DiagnosticEvent::new(
            event_codes::DEVICE_CHANGE,
            Severity::Warning,
            self.shared.mirror.load().1,
            "output device changed; rebuilding the output chain",
        ));
        // Stop the old stream (direct mode hands its graph back via Drop).
        let old = self.shared.sink.lock().expect("sink mutex").take();
        drop(old);

        let device = match device_for_uid(self.config.output_device_id.as_deref()) {
            Ok(device) => device,
            Err(error) => {
                self.device_unavailable(&format!(
                    "no output device available after change: {}",
                    error.message
                ));
                return;
            }
        };
        let adapt_sample_rate = match self.config.device_rate_policy {
            DeviceRatePolicy::AdaptDevice => Some(self.project_sample_rate),
            DeviceRatePolicy::Resample => None,
        };
        let prepared = match PreparedStream::prepare(StreamRequest {
            device,
            adapt_sample_rate,
            target_buffer_frames: self.block_size as u32,
            min_buffer_frames: 64,
            events: self.device_tx.clone(),
        }) {
            Ok(prepared) => prepared,
            Err(error) => {
                self.device_unavailable(&format!(
                    "failed to open the new output device: {}",
                    error.message
                ));
                return;
            }
        };
        let info = prepared.info().clone();
        if !valid_stream(&info) {
            self.device_unavailable("invalid device sample rate, channels or slice size");
            return;
        }
        for note in &info.diagnostics {
            self.shared.push_pending(DiagnosticEvent::new(
                event_codes::DEVICE_CHANGE,
                Severity::Warning,
                0,
                note,
            ));
        }

        let mode = *self.shared.mode.lock().expect("mode mutex");
        let pull = match mode {
            Mode::Buffered => {
                let (ring, resampler, dev_block) = build_chain(
                    &info,
                    &self.config,
                    self.project_sample_rate,
                    self.block_size,
                );
                self.shared
                    .ring_depth_frames
                    .store(ring.capacity_frames(), Ordering::Relaxed);
                self.shared.resampler_delay_bits.store(
                    resampler
                        .as_ref()
                        .map(|r| r.group_delay_project_frames())
                        .unwrap_or(0.0)
                        .to_bits(),
                    Ordering::Relaxed,
                );
                let workgroup = prepared.io_workgroup();
                #[cfg(target_os = "macos")]
                if workgroup.is_some() {
                    crate::parallel::RtPool::global().set_workgroup(workgroup.clone());
                }
                let sent = self.shared.send(WorkerMsg::Reconfigure(Box::new(Reconfig {
                    ring: ring.clone(),
                    resampler,
                    dev_block_frames: dev_block,
                    layout: DeviceLayout::from(&info),
                    convert_buf: vec![0.0; dev_block * info.channels as usize],
                    resample_buf: vec![0.0; (dev_block + SRC_SLACK) * info.channels as usize],
                    workgroup,
                })));
                if sent.is_err() {
                    self.device_unavailable("device reconfiguration queue is full");
                    return;
                }
                prime_ring(&ring, &info);
                make_buffered_pull(
                    ring,
                    self.shared.counters.clone(),
                    self.shared.callback_events.clone(),
                    self.shared.mirror.clone(),
                    Some(self.shared.worker_wake.clone()),
                )
            }
            Mode::Direct => {
                let graph = self.shared.return_slot.lock().expect("return slot").take();
                let Some(graph) = graph else {
                    self.device_unavailable(
                        "direct-mode graph was lost during device rebuild; playback paused",
                    );
                    return;
                };
                let resample = info.sample_rate != self.project_sample_rate;
                if resample || info.frames_per_slice as usize != self.block_size {
                    // Direct is no longer possible on the new device: fall
                    // back to buffered and keep playing (03 §低延迟和设备).
                    self.shared.push_pending(DiagnosticEvent::new(
                        event_codes::MODE_FALLBACK,
                        Severity::Warning,
                        0,
                        "new device is incompatible with direct mode; falling back to buffered",
                    ));
                    *self.shared.mode.lock().expect("mode mutex") = Mode::Buffered;
                    let (ring, resampler, dev_block) = build_chain(
                        &info,
                        &self.config,
                        self.project_sample_rate,
                        self.block_size,
                    );
                    self.shared
                        .ring_depth_frames
                        .store(ring.capacity_frames(), Ordering::Relaxed);
                    let workgroup = prepared.io_workgroup();
                    spawn_worker(
                        &self.shared,
                        graph,
                        ring.clone(),
                        resampler,
                        dev_block,
                        DeviceLayout::from(&info),
                        None,
                        workgroup,
                    );
                    prime_ring(&ring, &info);
                    make_buffered_pull(
                        ring,
                        self.shared.counters.clone(),
                        self.shared.callback_events.clone(),
                        self.shared.mirror.clone(),
                        Some(self.shared.worker_wake.clone()),
                    )
                } else {
                    let core = DirectCore::new(
                        graph,
                        self.shared.return_slot.clone(),
                        self.shared.commands.clone(),
                        self.shared.retired.clone(),
                        self.shared.worker_events.clone(),
                        self.shared.counters.clone(),
                        self.shared.mirror.clone(),
                        DeviceLayout::from(&info),
                    );
                    core.into_pull()
                }
            }
        };

        match prepared.start(pull) {
            Ok(sink) => {
                *self.shared.sink.lock().expect("sink mutex") =
                    Some(Box::new(sink) as Box<dyn RunningSink>);
            }
            Err(error) => {
                self.device_unavailable(&format!(
                    "failed to start the new output device: {}",
                    error.message
                ));
            }
        }
        // Drop listener events raised by our own negotiation.
        while self.device_rx.try_recv().is_ok() {}
    }

    /// No usable device: transport pauses and the error surfaces as a
    /// diagnostic (03 §错误与恢复).
    fn device_unavailable(&mut self, message: &str) {
        self.shared.push_pending(DiagnosticEvent::new(
            event_codes::DEVICE_UNAVAILABLE,
            Severity::Error,
            0,
            message,
        ));
        let _ = self.shared.send(WorkerMsg::Transport(TransportCmd::Pause));
    }
}
