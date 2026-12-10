//! One graph segment: events, instruments, inserts, mixer, and output capture.
use super::*;
use oxitone_core::OxitoneError;
use oxitone_graph::execution::Execution;

impl RenderGraph {
    pub(super) fn process_segment<E: Execution>(
        &mut self,
        out_l: &mut [f32],
        out_r: &mut [f32],
        first: bool,
        observer: &mut impl Observer,
    ) -> Result<(), OxitoneError> {
        let frames = out_l.len().min(self.block_size);
        if !self.transport.running() {
            for slot in out_l.iter_mut() {
                *slot = 0.0;
            }
            for slot in out_r.iter_mut() {
                *slot = 0.0;
            }
            return Ok(());
        }
        let cur = self.transport.cursor;
        let end = cur + frames as u64;
        let beat = self.plan.tempo.frame_to_beat(cur).to_f64();
        let bpm = self.plan.tempo.bpm_at_frame(cur);
        let position = if self.isolated {
            self.process_position()
        } else {
            Default::default()
        };

        for channel in &mut self.channels {
            channel.stage_initial();
        }

        // Host parameter events due at or before this block's start
        // (control rate, ahead of automation application).
        while let Some(event) = self.param_queue.front() {
            if event.frame > cur {
                break;
            }
            let event = self.param_queue.pop_front().expect("front checked");
            crate::bindings::apply_rt_target(self, &event.target, event.value);
        }

        // Control-rate automation and parameter staging.
        apply_bindings(self, beat, first);
        if cur > 0 && self.continuous_frame == 0 {
            self.seeked_nonzero = true;
        }
        let use_beat_lock = !self.plan.tempo.is_constant() || self.seeked_nonzero;
        let beat_at_signed = |signed_frame: i64| -> f64 {
            if signed_frame >= 0 {
                self.plan.tempo.frame_to_beat_f64(signed_frame as u64)
            } else {
                (signed_frame as f64 / self.sample_rate) * (self.plan.tempo.bpm_at_frame(0) / 60.0)
            }
        };
        let base_transport = oxitone_graph::TransportInfo {
            block_start_frame: cur,
            block_start_beat: self.plan.tempo.frame_to_beat_f64(cur),
            block_end_beat: self.plan.tempo.frame_to_beat_f64(end),
            bpm,
            is_playing: true,
            tempo_is_constant: self.plan.tempo.is_constant(),
            seeked: self.seeked_nonzero,
            loop_active: self.transport.loop_region.is_some(),
            beat_lock: false,
            sync_rate_beats: 0.0,
        };
        for channel in &mut self.channels {
            channel.transport = Some(base_transport);
            for insert in &mut channel.inserts {
                insert.stage_tempo(bpm);
                let mut transport = base_transport;
                if use_beat_lock {
                    if let Some(rb) = insert.active_rate_beats() {
                        let lookahead = insert.instance.sync_lookahead_frames() as i64;
                        transport.block_start_beat = beat_at_signed(cur as i64 - lookahead);
                        transport.block_end_beat = beat_at_signed(end as i64 - lookahead);
                        transport.beat_lock = true;
                        transport.sync_rate_beats = rb;
                    }
                }
                insert.transport = Some(transport);
            }
        }
        self.mixer.set_transport(base_transport);
        for beat_param in &mut self.mixer_beat_params {
            if let Some((index, seconds)) = beat_param.state.poll(bpm) {
                self.mixer.set_insert_parameter_at(
                    beat_param.bus_index,
                    beat_param.insert,
                    index,
                    seconds,
                );
            }
            if beat_param.is_rate_beats
                && use_beat_lock
                && beat_param.state.active
                && beat_param.state.beats > 0.0
            {
                let lookahead = self
                    .mixer
                    .insert_sync_lookahead_frames(beat_param.bus_index, beat_param.insert)
                    as i64;
                let mut transport = base_transport;
                transport.block_start_beat = beat_at_signed(cur as i64 - lookahead);
                transport.block_end_beat = beat_at_signed(end as i64 - lookahead);
                transport.beat_lock = true;
                transport.sync_rate_beats = beat_param.state.beats;
                self.mixer.set_insert_transport(
                    beat_param.bus_index,
                    beat_param.insert,
                    Some(transport),
                );
            }
        }

        // Note dispatch (swing-aware) and instrument render.
        let eval_ctx = self.eval_ctx;
        let plan = &self.plan;
        self.dispatcher.dispatch_observed(
            plan,
            &mut self.channels,
            &self.channel_index,
            cur,
            end,
            |channel, event_beat| match plan.channels[channel].swing_binding {
                Some(binding) => binding_value_at(&plan.bindings[binding], event_beat, &eval_ctx),
                None => plan.channels[channel].swing,
            },
            |frame, event| observer.event(frame, event),
        );
        if let Some(preview) = &self.preview {
            let epoch = preview.epoch.load(std::sync::atomic::Ordering::Relaxed);
            for (node, channel) in preview.channels.iter().zip(&self.channels) {
                node.echo(cur, epoch, &channel.notes);
            }
        }
        self.process_channels::<E>(frames, cur, &position, observer)?;
        let sample_rate = self.sample_rate;

        // Mixer buses (inputs in channel order: part of the deterministic
        // summation order; pre-resolved bus indices avoid map lookups).
        let inputs = self.channels.iter().flat_map(|channel| {
            std::iter::once(IndexedChannelInput {
                bus_index: channel.bus_index,
                left: &channel.delayed_l[..frames],
                right: &channel.delayed_r[..frames],
            })
            .chain(
                channel
                    .output_routes
                    .iter()
                    .map(move |route| route.input(frames)),
            )
        });
        if self.mixer.has_parallel_level() {
            self.mixer.process_indexed_parallel_with::<E>(
                inputs,
                &mut self.master_l[..frames],
                &mut self.master_r[..frames],
                &position,
                crate::parallel::RtPool::global(),
            )?;
        } else {
            self.mixer.process_indexed_with::<E>(
                inputs,
                &mut self.master_l[..frames],
                &mut self.master_r[..frames],
                &position,
            )?;
        }

        // Metronome (pre-limiter), then the master protection limiter.
        if let Some(metronome) = &mut self.metronome {
            for slot in &mut self.metro_l[..frames] {
                *slot = 0.0;
            }
            for slot in &mut self.metro_r[..frames] {
                *slot = 0.0;
            }
            let (metro_l, metro_r, master_l, master_r) = (
                &mut self.metro_l,
                &mut self.metro_r,
                &mut self.master_l,
                &mut self.master_r,
            );
            metronome.render_add(
                &self.plan,
                cur,
                &mut metro_l[..frames],
                &mut metro_r[..frames],
            );
            for i in 0..frames {
                master_l[i] += metro_l[i];
                master_r[i] += metro_r[i];
            }
        }
        match &mut self.limiter {
            Some(limiter) => {
                let inputs: [&[f32]; 2] = [&self.master_l[..frames], &self.master_r[..frames]];
                let mut outputs: [&mut [f32]; 2] =
                    [&mut self.limited_l[..frames], &mut self.limited_r[..frames]];
                let mut ctx = oxitone_graph::ProcessContext {
                    frames,
                    sample_rate,
                    inputs: &inputs,
                    outputs: &mut outputs,
                    note_events: &[],
                    parameter_events: &[],
                    sidechain: None,
                    transport: None,
                };
                limiter.process(&mut ctx);
            }
            None => {
                self.limited_l[..frames].copy_from_slice(&self.master_l[..frames]);
                self.limited_r[..frames].copy_from_slice(&self.master_r[..frames]);
            }
        }

        // NaN/Inf guard: mute the block and latch the fault flag.
        let clean = self.limited_l[..frames]
            .iter()
            .chain(self.limited_r[..frames].iter())
            .all(|x| x.is_finite());
        if clean {
            out_l[..frames].copy_from_slice(&self.limited_l[..frames]);
            out_r[..frames].copy_from_slice(&self.limited_r[..frames]);
        } else {
            self.faulted = true;
            for slot in out_l.iter_mut() {
                *slot = 0.0;
            }
            for slot in out_r.iter_mut() {
                *slot = 0.0;
            }
        }

        if let Some(preview) = &self.preview {
            for (node, channel) in preview.channels.iter().zip(&self.channels) {
                node.capture(&channel.delayed_l[..frames], &channel.delayed_r[..frames]);
            }
            for (index, node) in preview.buses.iter().enumerate() {
                if node.id == "mix_master" {
                    node.capture(&out_l[..frames], &out_r[..frames]);
                } else {
                    let (left, right) = self.mixer.preview_output(index);
                    node.capture(&left[..frames], &right[..frames]);
                }
            }
        }
        self.transport.advance(frames as u64);
        self.continuous_frame = self.continuous_frame.saturating_add(frames as u64);
        Ok(())
    }
}
