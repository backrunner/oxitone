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

    fn handle(&self, event: DeviceEvent) {
        if self.simulated {
            return;
        }
        self.change(event, |target| {
            target.prepare(
                &self.config,
                self.project_sample_rate,
                self.block_size,
                self.device_tx.clone(),
            )
        });
    }

    /// All device work is confined to the monitor. Tests supply an already
    /// negotiated simulated sink in place of the HAL property calls.
    fn change(
        &self,
        event: DeviceEvent,
        prepare: impl FnOnce(OutputTarget) -> Result<Prepared, OxitoneError>,
    ) {
        let replacement = self
            .rebuild(event, prepare)
            .and_then(|next| next.map(|(output, pull)| output.start(pull)).transpose());
        match replacement {
            Ok(Some(sink)) => *self.shared.sink.lock().expect("sink mutex") = Some(sink),
            Ok(None) => {}
            Err(error) => self.device_unavailable(&error.message),
        }
    }

    fn rebuild(
        &self,
        event: DeviceEvent,
        prepare: impl FnOnce(OutputTarget) -> Result<Prepared, OxitoneError>,
    ) -> Result<Option<(Prepared, Pull)>, OxitoneError> {
        let pause = self.config.device_change_policy == DeviceChangePolicy::Pause;
        if pause {
            self.shared
                .send(WorkerMsg::Transport(TransportCmd::Pause))?;
            self.shared.push_pending(DiagnosticEvent::new(
                event_codes::DEVICE_CHANGE,
                Severity::Warning,
                self.shared.mirror.load().1,
                "output device changed; transport paused (deviceChangePolicy: 'pause')",
            ));
            // Keep the current route. Its own clock and slice changes invalidate
            // the old converter or direct pull even while transport is paused.
            match event {
                DeviceEvent::DefaultDeviceChanged => return Ok(None),
                DeviceEvent::DeviceRemoved => {
                    return Err(device_unavailable("the selected output device was removed"));
                }
                DeviceEvent::NominalRateChanged
                | DeviceEvent::BufferSizeChanged
                | DeviceEvent::OutputFormatChanged => {}
            }
        } else {
            self.shared.push_pending(DiagnosticEvent::new(
                event_codes::DEVICE_CHANGE,
                Severity::Warning,
                self.shared.mirror.load().1,
                "output device changed; rebuilding the output chain",
            ));
        }

        let old = self.shared.sink.lock().expect("sink mutex").take();
        let target = if pause {
            let current = old
                .as_ref()
                .ok_or_else(|| device_unavailable("no active output to refresh"))?;
            OutputTarget::Current(current.info().device)
        } else {
            OutputTarget::Selected
        };
        drop(old);
        // Coalesce old notifications before reading the live device. Do not
        // discard changes reported by the new listener after it starts.
        for pending in self.device_rx.try_iter() {
            if pause && pending == DeviceEvent::DeviceRemoved {
                return Err(device_unavailable("the selected output device was removed"));
            }
        }
        let prepared = prepare(target)?;
        let pull = output::rebuild_pull(
            &self.shared,
            &self.config,
            self.project_sample_rate,
            self.block_size,
            &prepared,
        )?;
        Ok(Some((prepared, pull)))
    }

    fn device_unavailable(&self, message: &str) {
        let old = self.shared.sink.lock().expect("sink mutex").take();
        drop(old);
        self.shared.push_pending(DiagnosticEvent::new(
            event_codes::DEVICE_UNAVAILABLE,
            Severity::Error,
            0,
            message,
        ));
        // A stopped direct callback cannot drain a queued pause. Its graph
        // has been returned to the control thread, so apply it here.
        if let Some(graph) = self
            .shared
            .return_slot
            .lock()
            .expect("return slot")
            .as_mut()
        {
            super::super::worker::apply_transport(graph, &TransportCmd::Pause, &self.shared.mirror);
        } else {
            let _ = self.shared.send(WorkerMsg::Transport(TransportCmd::Pause));
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/realtime/session/monitor.rs"]
mod tests;
