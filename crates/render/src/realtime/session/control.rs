//! Control-thread transport, parameter scheduling, graph swaps, and diagnostics.
use super::*;

impl RealtimeSession {
    /// Send a transport command; takes effect at the ring horizon. The
    /// returned state is the predicted post-command state.
    pub fn transport(&self, cmd: TransportCmd) -> Result<(TransportState, u64), OxitoneError> {
        if matches!(cmd, TransportCmd::Play { .. })
            && self.shared.sink.lock().expect("sink mutex").is_none()
        {
            return Err(device_unavailable("no output device is active"));
        }
        let mut predicted = self.predicted.lock().expect("predicted mutex");
        let next = match &cmd {
            TransportCmd::Play { from, .. } => {
                (TransportState::Playing, from.unwrap_or(predicted.1))
            }
            TransportCmd::Pause => (TransportState::Paused, predicted.1),
            TransportCmd::Stop => (TransportState::Stopped, 0),
            TransportCmd::Seek { frame } => (predicted.0, *frame),
        };
        self.shared.send(WorkerMsg::Transport(cmd))?;
        *predicted = next;
        Ok(next)
    }

    /// Enqueue a pre-resolved parameter event (resolved against the
    /// session's `ParamTargetIndex` by the caller).
    pub fn enqueue_parameter(
        &self,
        event: crate::params::QueuedParameterEvent,
    ) -> Result<(), OxitoneError> {
        let slots = self
            .parameter_slots
            .lock()
            .expect("parameter producer mutex");
        if !slots.reserve() {
            self.shared
                .counters
                .queue_drops
                .fetch_add(1, Ordering::Relaxed);
            return Err(OxitoneError::new(
                codes::REALTIME_FAULT,
                "realtime parameter schedule is full; retry after playback advances",
            ));
        }
        self.shared
            .send(WorkerMsg::Param(event))
            .inspect_err(|_| slots.release())
    }

    /// Toggle the graph's preallocated click at the ring horizon; no transport seek.
    /// Graphs must be compiled with `metronome_level: Some(...)` to provide a click.
    pub fn set_metronome_enabled(&self, enabled: bool) -> Result<(), OxitoneError> {
        self.shared.send(WorkerMsg::Metronome(enabled))
    }

    /// Swap the compiled graph at the next block boundary.
    pub fn replace_graph(&self, mut graph: Box<RenderGraph>) -> Result<(), OxitoneError> {
        if graph.requires_isolation()
            && *self.shared.mode.lock().expect("mode mutex") == Mode::Direct
        {
            return Err(OxitoneError::new(
                codes::PLUGIN_CAPABILITY_UNSUPPORTED,
                "adding isolated plugins to a direct session requires recompiling in buffered mode",
            ));
        }
        if graph.sample_rate() != self.project_sample_rate || graph.block_size() != self.block_size
        {
            return Err(OxitoneError::new(
                codes::INVALID_PROJECT,
                "sample rate and block size cannot change during a realtime session",
            ));
        }
        let next_tempo = graph.plan().tempo.clone();
        let next_slots = graph.param_queue.prepare_realtime();
        let mut slots = self
            .parameter_slots
            .lock()
            .expect("parameter producer mutex");
        self.shared.send(WorkerMsg::ReplaceGraph(graph))?;
        *slots = next_slots;
        *self.tempo.lock().expect("tempo mutex") = next_tempo;
        Ok(())
    }

    /// Graph generation currently active on the render thread (ack for hot swaps).
    pub fn active_graph_generation(&self) -> u64 {
        self.shared.mirror.generation()
    }

    /// Current cursor as the render thread reports it.
    pub fn cursor(&self) -> u64 {
        self.shared.mirror.load().1
    }

    /// Transport state as the render thread reports it.
    pub fn transport_state(&self) -> TransportState {
        self.shared.mirror.load().0
    }

    pub fn beat_to_frame(&self, beat: Beat) -> u64 {
        self.tempo.lock().expect("tempo mutex").beat_to_frame(beat)
    }

    /// Resolve timecode on the control thread at the compiled project rate.
    pub fn seconds_to_frame(&self, seconds: f64) -> Result<u64, OxitoneError> {
        self.tempo
            .lock()
            .expect("tempo mutex")
            .seconds_to_frame(seconds)
    }

    /// Output latency breakdown in project-rate frames plus seconds.
    pub fn output_latency(&self) -> Result<OutputLatencyReport, OxitoneError> {
        let sink = self.shared.sink.lock().expect("sink mutex");
        let sink = sink
            .as_ref()
            .ok_or_else(|| device_unavailable("no output device is active"))?;
        let info = sink.info();
        let ratio = self.project_sample_rate / info.sample_rate;
        let scale = |frames: u64| (frames as f64 * ratio).round() as u64;
        let mode = *self.shared.mode.lock().expect("mode mutex");
        let ring = match mode {
            Mode::Direct => 0,
            Mode::Buffered => scale(self.shared.ring_depth_frames.load(Ordering::Relaxed) as u64),
        };
        let resampler =
            f64::from_bits(self.shared.resampler_delay_bits.load(Ordering::Relaxed)).round() as u64;
        // Variable-size devices report the upper bound of the current configuration.
        let device_buffer = scale(u64::from(info.max_frames_per_slice));
        let safety_offset = scale(u64::from(info.safety_offset_frames));
        let device_latency = scale(u64::from(info.device_latency_frames));
        let frames = ring + resampler + device_buffer + safety_offset + device_latency;
        Ok(OutputLatencyReport {
            project_sample_rate: self.project_sample_rate,
            device_sample_rate: info.sample_rate,
            frames,
            seconds: frames as f64 / self.project_sample_rate,
            ring,
            resampler,
            device_buffer,
            safety_offset,
            device_latency,
        })
    }

    /// Counters plus all diagnostic events raised since the last call.
    /// Underrun events are enriched with the busiest channel (best-effort
    /// attribution, 03 §线程模型).
    pub fn snapshot_diagnostics(&self) -> DiagnosticsSnapshot {
        let mut events: Vec<DiagnosticEvent> = self
            .shared
            .pending_events
            .lock()
            .map(|mut pending| pending.drain(..).collect())
            .unwrap_or_default();
        while let Some(event) = self.shared.worker_events.pop() {
            events.push(event);
        }
        while let Some(event) = self.shared.callback_events.pop() {
            events.push(event);
        }
        let hottest = self.shared.counters.hottest_channel.load(Ordering::Relaxed);
        let hottest_name = self
            .channel_ids
            .get(hottest)
            .cloned()
            .unwrap_or_else(|| "unknown".to_string());
        let events = events
            .into_iter()
            .map(|event| {
                if event.code != event_codes::UNDERRUN {
                    return event;
                }
                DiagnosticEvent::new(
                    event.code,
                    event.severity,
                    event.frame,
                    &format!(
                        "ring underrun; slice muted, transport continues (busiest channel: {hottest_name})"
                    ),
                )
            })
            .collect();
        self.shared.counters.snapshot(events)
    }
}
