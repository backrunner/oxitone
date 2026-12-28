//! Control-thread transport, parameter scheduling, graph swaps, and diagnostics.
use super::*;

/// The control thread updates these together only after enqueueing a swap.
/// The worker can still be rendering an older graph at that point.
pub(super) struct SubmittedGraph {
    generation: u64,
    channel_ids: Vec<String>,
    slots: crate::param_queue::ParameterSlots,
    tempo: CompiledTempoMap,
}

impl SubmittedGraph {
    pub(super) fn prepare(graph: &mut RenderGraph) -> Self {
        Self {
            generation: graph.generation(),
            channel_ids: graph.channel_ids(),
            slots: graph.param_queue.prepare_realtime(),
            tempo: graph.plan().tempo.clone(),
        }
    }
}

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
        let submitted = self.submitted.lock().expect("submitted graph mutex");
        if !submitted.slots.reserve() {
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
            .inspect_err(|_| submitted.slots.release())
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
        let next = SubmittedGraph::prepare(&mut graph);
        let mut submitted = self.submitted.lock().expect("submitted graph mutex");
        self.shared.send(WorkerMsg::ReplaceGraph(graph))?;
        *submitted = next;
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
        self.submitted
            .lock()
            .expect("submitted graph mutex")
            .tempo
            .beat_to_frame(beat)
    }

    /// Resolve timecode on the control thread at the compiled project rate.
    pub fn seconds_to_frame(&self, seconds: f64) -> Result<u64, OxitoneError> {
        self.submitted
            .lock()
            .expect("submitted graph mutex")
            .tempo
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
        if !self.shared.callback_events.is_empty() {
            let submitted = self.submitted.lock().expect("submitted graph mutex");
            while let Some(event) = self.shared.callback_events.pop() {
                events.push(event.diagnostic(submitted.generation, &submitted.channel_ids));
            }
        }
        self.shared.counters.snapshot(events)
    }
}
