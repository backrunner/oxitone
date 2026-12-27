//! Validate device configuration, prepare resources and start one output chain.
use super::monitor::spawn_monitor;
use super::*;

impl RealtimeSession {
    /// Start a session on a real CoreAudio output device.
    pub fn start(
        graph: Box<RenderGraph>,
        config: RealtimeConfig,
    ) -> Result<Self, SessionStartError> {
        Self::start_inner(graph, config, None, None)
    }

    /// Start a session on the simulated sink (tests and the soak harness;
    /// macOS has no null output device). `worker_jitter` injects
    /// deterministic worker-side preemption for the jitter benchmark.
    pub fn start_simulated(
        graph: Box<RenderGraph>,
        config: RealtimeConfig,
        sink: SimulatedSinkConfig,
        worker_jitter: Option<JitterConfig>,
    ) -> Result<Self, SessionStartError> {
        Self::start_inner(graph, config, Some(sink), worker_jitter)
    }

    fn start_inner(
        mut graph: Box<RenderGraph>,
        config: RealtimeConfig,
        simulated: Option<SimulatedSinkConfig>,
        worker_jitter: Option<JitterConfig>,
    ) -> Result<Self, SessionStartError> {
        let project_sample_rate = graph.sample_rate();
        let block_size = graph.block_size();
        let tempo = graph.plan().tempo.clone();
        let channel_ids = graph.channel_ids();
        let (device_event_tx, device_event_rx) = channel();

        let prepared = match &simulated {
            Some(config) => Prepared::Simulated(SimulatedSinkConfig {
                sample_rate: config.sample_rate,
                frames_per_slice: config.frames_per_slice,
                channels: config.channels,
                latency_frames: config.latency_frames,
                safety_offset_frames: config.safety_offset_frames,
            }),
            None => {
                let device = match device_for_uid(config.output_device_id.as_deref()) {
                    Ok(device) => device,
                    Err(error) => return Err(SessionStartError::new(error, graph)),
                };
                let adapt_sample_rate = match config.device_rate_policy {
                    DeviceRatePolicy::AdaptDevice => Some(project_sample_rate),
                    DeviceRatePolicy::Resample => None,
                };
                let request = StreamRequest {
                    device,
                    adapt_sample_rate,
                    target_buffer_frames: block_size as u32,
                    min_buffer_frames: 64,
                    events: device_event_tx.clone(),
                };
                match PreparedStream::prepare(request) {
                    Ok(prepared) => Prepared::CoreAudio(prepared),
                    Err(error) => return Err(SessionStartError::new(error, graph)),
                }
            }
        };
        let info = prepared.info();
        if !valid_stream(&info) {
            return Err(SessionStartError::new(
                device_unavailable("invalid device sample rate, channels or slice size"),
                graph,
            ));
        }

        let shared = Arc::new(Shared {
            commands: Arc::new(SpscQueue::new(COMMAND_QUEUE_CAPACITY)),
            retired: Arc::new(SpscQueue::new(COMMAND_QUEUE_CAPACITY)),
            worker_stop: Arc::new(AtomicBool::new(false)),
            worker_wake: Arc::new(WorkerWake::new()),
            worker_events: Arc::new(SpscQueue::new(EVENT_QUEUE_CAPACITY)),
            callback_events: Arc::new(SpscQueue::new(EVENT_QUEUE_CAPACITY)),
            counters: Arc::new(RtCounters::new()),
            mirror: Arc::new(TransportMirror::default()),
            sink: Mutex::new(None),
            mode: Mutex::new(Mode::Buffered),
            worker: Mutex::new(None),
            return_slot: Arc::new(Mutex::new(None)),
            ring_depth_frames: AtomicUsize::new(0),
            resampler_delay_bits: AtomicU64::new(0f64.to_bits()),
            monitor_stop: AtomicBool::new(false),
            pending_events: Mutex::new(Vec::new()),
        });
        for note in &info.diagnostics {
            shared.push_pending(DiagnosticEvent::new(
                event_codes::DEVICE_CHANGE,
                Severity::Warning,
                0,
                note,
            ));
        }

        let resample = info.sample_rate != project_sample_rate;
        let direct_ok = !graph.requires_isolation()
            && !resample
            && info.frames_per_slice as usize == block_size;
        let mode = match config.latency_mode {
            LatencyMode::Direct if direct_ok => Mode::Direct,
            LatencyMode::Direct => {
                shared.push_pending(DiagnosticEvent::new(
                    event_codes::MODE_FALLBACK,
                    Severity::Warning,
                    0,
                    "direct mode requires callback-safe plugins, matching sample rates and block sizes; using buffered mode",
                ));
                Mode::Buffered
            }
            LatencyMode::Buffered => Mode::Buffered,
        };
        *shared.mode.lock().expect("mode mutex") = mode;

        let parameter_slots = graph.param_queue.prepare_realtime();
        let mut graph = Some(graph);
        let pull = match mode {
            Mode::Buffered => {
                let (ring, resampler, dev_block) =
                    build_chain(&info, &config, project_sample_rate, block_size);
                shared
                    .ring_depth_frames
                    .store(ring.capacity_frames(), Ordering::Relaxed);
                let workgroup = prepared.io_workgroup();
                #[cfg(target_os = "macos")]
                if workgroup.is_some() {
                    crate::parallel::RtPool::global().set_workgroup(workgroup.clone());
                }
                spawn_worker(
                    &shared,
                    graph.take().expect("graph present"),
                    ring.clone(),
                    resampler,
                    dev_block,
                    DeviceLayout::from(&info),
                    worker_jitter,
                    workgroup,
                );
                prime_ring(&ring, &info);
                make_buffered_pull(
                    ring,
                    shared.counters.clone(),
                    shared.callback_events.clone(),
                    shared.mirror.clone(),
                    Some(shared.worker_wake.clone()),
                )
            }
            Mode::Direct => {
                shared.ring_depth_frames.store(0, Ordering::Relaxed);
                let core = DirectCore::new(
                    graph.take().expect("graph present"),
                    shared.return_slot.clone(),
                    shared.commands.clone(),
                    shared.retired.clone(),
                    shared.worker_events.clone(),
                    shared.counters.clone(),
                    shared.mirror.clone(),
                    DeviceLayout::from(&info),
                );
                core.into_pull()
            }
        };

        let sink = match prepared.start(pull) {
            Ok(sink) => sink,
            Err(error) => {
                // The pull closure (and, in direct mode, its DirectCore)
                // was dropped with the failed start, so the graph is
                // already parked; a buffered worker must be shut down
                // first.
                let graph = stop_worker_and_recover(&shared)
                    .expect("graph recovered after sink start failure");
                return Err(SessionStartError::new(error, graph));
            }
        };
        *shared.sink.lock().expect("sink mutex") = Some(sink);

        let monitor = spawn_monitor(
            shared.clone(),
            config.clone(),
            project_sample_rate,
            block_size,
            device_event_rx,
            device_event_tx.clone(),
            simulated.is_some(),
        );

        Ok(Self {
            shared,
            project_sample_rate,
            block_size,
            tempo: Mutex::new(tempo),
            parameter_slots: Mutex::new(parameter_slots),
            channel_ids,
            _device_event_tx: device_event_tx,
            monitor: Some(monitor),
            predicted: Mutex::new((TransportState::Stopped, 0)),
        })
    }
}
