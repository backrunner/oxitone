//! Render one project block, adapt the device clock and publish whole frames.
use super::*;

impl WorkerCore {
    pub(crate) fn render_block(&mut self) {
        let Some(graph) = self.graph.as_mut() else {
            return;
        };
        let events = &self.events;
        let counters = &self.counters;
        let push_event = |event: DiagnosticEvent| {
            EventProducer {
                queue: events,
                drops: &counters.queue_drops,
            }
            .push(event);
        };
        let started = Instant::now();
        if let Err(error) =
            graph.process_isolated_block(&mut self.block_left, &mut self.block_right)
        {
            push_event(DiagnosticEvent::new(
                event_codes::REALTIME_FAULT,
                Severity::Error,
                graph.transport().cursor,
                &error.message,
            ));
        }
        counters.blocks.fetch_add(1, Ordering::Relaxed);

        if graph.faulted() && !self.fault_latched {
            self.fault_latched = true;
            counters.nan_blocks.fetch_add(1, Ordering::Relaxed);
            push_event(DiagnosticEvent::new(
                event_codes::REALTIME_FAULT,
                Severity::Error,
                graph.transport().cursor,
                "non-finite samples detected; block muted and transport stopped",
            ));
            graph.transport_mut().stop();
        }

        let frames = match self.resampler.as_mut() {
            Some(resampler) => resampler.process_block(
                &self.block_left[..self.block_size],
                &self.block_right[..self.block_size],
                &mut self.resample_buf,
                self.layout,
            ),
            None => {
                self.layout.write(
                    &self.block_left[..self.block_size],
                    &self.block_right[..self.block_size],
                    &mut self.convert_buf[..self.dev_block_frames * self.layout.channels],
                );
                self.dev_block_frames
            }
        };
        let written = match self.resampler.as_ref() {
            Some(_) => self
                .ring
                .write_frames(&self.resample_buf[..frames * self.layout.channels]),
            None => self
                .ring
                .write_frames(&self.convert_buf[..frames * self.layout.channels]),
        };
        debug_assert_eq!(written, frames, "caller checked ring headroom");
        counters
            .ring_occupancy_frames
            .store(self.ring.available_to_read_frames(), Ordering::Relaxed);
        if let Some(hottest) = graph.busiest_channel() {
            counters.hottest_channel.store(hottest, Ordering::Relaxed);
        }
        self.mirror.store(graph.state(), graph.transport().cursor);

        let nanos = started.elapsed().as_nanos() as u64;
        counters.record_block_time(nanos);
        let deadline_nanos = self.deadline.as_nanos() as u64;
        let load = nanos as f64 / deadline_nanos.max(1) as f64;
        self.load_ema = if self.load_ema == 0.0 {
            load
        } else {
            0.9 * self.load_ema + 0.1 * load
        };
        counters.store_engine_load(self.load_ema);
        if nanos > deadline_nanos {
            counters.deadline_misses.fetch_add(1, Ordering::Relaxed);
            let consecutive = counters.consecutive_misses.fetch_add(1, Ordering::Relaxed) + 1;
            if consecutive >= 3 {
                counters
                    .performance_warnings
                    .fetch_add(1, Ordering::Relaxed);
                counters.consecutive_misses.store(0, Ordering::Relaxed);
                push_event(DiagnosticEvent::new(
                    event_codes::PERFORMANCE_WARNING,
                    Severity::Warning,
                    graph.transport().cursor,
                    "render worker exceeded its deadline 3 blocks in a row; underrun is likely",
                ));
            }
        } else {
            counters.consecutive_misses.store(0, Ordering::Relaxed);
        }
    }
}
