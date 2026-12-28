//! Output negotiation and replacement on the control thread.
use super::*;

/// The pause policy must never reroute playback to a different device.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum OutputTarget {
    Selected,
    Current(u32),
}

impl OutputTarget {
    pub(super) fn prepare(
        self,
        config: &RealtimeConfig,
        project_rate: f64,
        block_size: usize,
        events: Sender<DeviceEvent>,
    ) -> Result<Prepared, OxitoneError> {
        let request = StreamRequest {
            device: match self {
                Self::Selected => device_for_uid(config.output_device_id.as_deref())?,
                Self::Current(device) => device,
            },
            adapt_sample_rate: match config.device_rate_policy {
                DeviceRatePolicy::AdaptDevice => Some(project_rate),
                DeviceRatePolicy::Resample => None,
            },
            target_buffer_frames: block_size as u32,
            min_buffer_frames: 64,
            events,
        };
        let stream = match self {
            Self::Selected => PreparedStream::prepare(request)?,
            Self::Current(_) => PreparedStream::refresh(request)?,
        };
        Ok(Prepared::CoreAudio(stream))
    }
}

/// The old sink must have stopped. DirectCore returns its graph on Drop,
/// while a buffered worker stays alive and receives a new device chain.
pub(super) fn rebuild_pull(
    shared: &Arc<Shared>,
    config: &RealtimeConfig,
    project_rate: f64,
    block_size: usize,
    prepared: &Prepared,
) -> Result<Pull, OxitoneError> {
    let info = prepared.info();
    if !valid_stream(&info) {
        return Err(device_unavailable(
            "invalid device sample rate, channels or slice size",
        ));
    }
    for note in &info.diagnostics {
        shared.push_pending(DiagnosticEvent::new(
            event_codes::DEVICE_CHANGE,
            Severity::Warning,
            0,
            note,
        ));
    }

    let layout = DeviceLayout::from(&info);
    let mode = *shared.mode.lock().expect("mode mutex");
    let graph = if mode == Mode::Direct {
        let graph = shared
            .return_slot
            .lock()
            .expect("return slot")
            .take()
            .ok_or_else(|| device_unavailable("missing direct-mode graph during device rebuild"))?;
        if direct_compatible(&info, project_rate, block_size) {
            return Ok(DirectCore::new(
                graph,
                shared.return_slot.clone(),
                shared.commands.clone(),
                shared.retired.clone(),
                shared.worker_events.clone(),
                shared.counters.clone(),
                shared.mirror.clone(),
                layout,
            )
            .into_pull());
        }
        shared.push_pending(DiagnosticEvent::new(
            event_codes::MODE_FALLBACK,
            Severity::Warning,
            0,
            "new device is incompatible with direct mode; falling back to buffered",
        ));
        *shared.mode.lock().expect("mode mutex") = Mode::Buffered;
        Some(graph)
    } else {
        None
    };

    let (ring, resampler, dev_block) = build_chain(&info, config, project_rate, block_size);
    shared
        .ring_depth_frames
        .store(ring.capacity_frames(), Ordering::Relaxed);
    let workgroup = prepared.io_workgroup();
    #[cfg(target_os = "macos")]
    if matches!(prepared, Prepared::CoreAudio(_)) {
        crate::parallel::RtPool::global().set_workgroup(workgroup.clone());
    }
    let wake = PullWake::new(&shared.worker_wake, dev_block, resampler.as_deref());
    if let Some(graph) = graph {
        spawn_worker(
            shared,
            graph,
            ring.clone(),
            resampler,
            dev_block,
            layout,
            None,
            workgroup,
        );
    } else {
        shared.resampler_delay_bits.store(
            resampler
                .as_ref()
                .map(|r| r.group_delay_project_frames())
                .unwrap_or(0.)
                .to_bits(),
            Ordering::Relaxed,
        );
        shared.send(WorkerMsg::Reconfigure(Box::new(Reconfig {
            ring: ring.clone(),
            resampler,
            dev_block_frames: dev_block,
            layout,
            convert_buf: vec![0.0; dev_block * info.channels as usize],
            resample_buf: vec![0.0; (dev_block + SRC_SLACK) * info.channels as usize],
            workgroup,
        })))?;
    }
    prime_ring(&ring, &info);
    Ok(make_buffered_pull(
        ring,
        shared.counters.clone(),
        shared.callback_events.clone(),
        shared.mirror.clone(),
        Some(wake),
    ))
}
