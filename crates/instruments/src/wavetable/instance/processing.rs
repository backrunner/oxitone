//! Walk host events in base-rate frames. Only render spans scale with oversampling.
use super::{arpeggiator::Key, expression::SCORE, p, Decimator, WavetableSynthInstance, SMOOTH_MS};
use oxitone_dsp::{gain_pan::OnePoleSmoother, voice::VoicePool};
use oxitone_graph::abi::{NoteEventKind, PluginInstance, ProcessContext};

impl PluginInstance for WavetableSynthInstance {
    fn insert_links(&self) -> Vec<oxitone_graph::abi::InsertLink> {
        self.config.performance.links(&self.values)
    }
    fn stage_midi(
        &mut self,
        events: &[oxitone_graph::midi::MidiEvent],
        payload: &[u8],
    ) -> Result<(), oxitone_core::OxitoneError> {
        self.midi
            .stage(events, payload, self.max_block / self.config.factor)
    }
    fn prepare(&mut self, sample_rate: f64, max_block_size: u32) {
        let sample_rate = sample_rate * self.config.factor as f64;
        let max_block = max_block_size as usize * self.config.factor;
        if max_block != self.max_block || sample_rate != self.sample_rate {
            self.decimator = Decimator::new(self.config.factor, max_block_size as usize);
            self.remaining = 0;
        }
        if sample_rate != self.sample_rate {
            self.sample_rate = sample_rate;
            self.tables = Self::build_tables(sample_rate);
            self.custom = self.config.build(sample_rate);
            self.arp = Default::default();
            self.midi.reset();
            self.pool = VoicePool::new();
            self.level = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.pan = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.mix = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.cutoff = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.resonance = OnePoleSmoother::new(sample_rate, SMOOTH_MS);
            self.fix_voice_sample_rates();
            self.mono_slot = None;
            self.held_count = 0;
            self.note_sequence = 0;
            self.input_channel = SCORE;
        }
        if max_block != self.max_block {
            self.max_block = max_block;
            self.mix_env = vec![0.0; max_block];
            self.cutoff_curve = vec![0.0; max_block];
            self.resonance_curve = vec![0.0; max_block];
        }
        self.snap_smoothers();
    }

    fn process(&mut self, ctx: &mut ProcessContext<'_>) {
        if ctx.frames == 0 {
            self.midi.clear();
            return;
        }
        let factor = self.config.factor;
        let host_cap = (self.max_block / factor).max(1);
        let specs = crate::wavetable::parameter_specs();
        // Mean tempo of the block, so synced curves and the arpeggiator land on the same beat
        // at every block size while tempo moves.
        let host_rate = self.sample_rate / factor as f64;
        let bpm = crate::block::mean_bpm(ctx.transport, ctx.frames, host_rate);
        let mut decimator = self.decimator.take();
        let mut chunk_start = 0usize;
        let mut chunk_len = ctx.frames.min(host_cap);
        if let Some(stage) = &mut decimator {
            let [bl, br] = stage.band(chunk_len);
            bl.fill(0.0);
            br.fill(0.0);
        } else {
            ctx.outputs[0][..ctx.frames].fill(0.0);
            ctx.outputs[1][..ctx.frames].fill(0.0);
        }
        let flush_decimator = |stage: &mut Decimator,
                               remaining: &mut u64,
                               start: usize,
                               len: usize,
                               outputs: &mut [&mut [f32]]| {
            let [bl, br] = stage.band(len);
            let last = bl
                .iter()
                .zip(br.iter())
                .rposition(|(l, r)| *l != 0. || *r != 0.);
            *remaining = match last {
                Some(index) => {
                    (2 * stage.latency()).saturating_sub((len - 1 - index / factor) as u64)
                }
                None => remaining.saturating_sub(len as u64),
            };
            stage.finish(start, len, outputs);
        };
        crate::block::walk_block(ctx.frames, ctx.note_events, ctx.parameter_events, |step| {
            use crate::block::Walk;
            match step {
                Walk::Parameters(events) => {
                    for event in events {
                        if let Some(index) = crate::params::index_of(specs, event.parameter_id) {
                            let value =
                                crate::params::sanitize_event_value(&specs[index], event.value);
                            self.set_parameter(index, value);
                        }
                    }
                }
                Walk::Notes(notes) => {
                    for note in notes {
                        self.input(Key {
                            channel: SCORE,
                            note: note.pitch,
                            velocity: match note.kind {
                                NoteEventKind::NoteOn => note.velocity,
                                NoteEventKind::NoteOff => 0.,
                            },
                        });
                    }
                }
                Walk::Render(offset, len) => {
                    let mut pos = offset;
                    while pos < offset + len {
                        if pos >= chunk_start + chunk_len {
                            if let Some(stage) = &mut decimator {
                                flush_decimator(
                                    stage,
                                    &mut self.remaining,
                                    chunk_start,
                                    chunk_len,
                                    ctx.outputs,
                                );
                            }
                            chunk_start = pos;
                            chunk_len = (ctx.frames - chunk_start).min(host_cap);
                            if let Some(stage) = &mut decimator {
                                let [bl, br] = stage.band(chunk_len);
                                bl.fill(0.0);
                                br.fill(0.0);
                            }
                        }
                        let cap_end = (offset + len).min(chunk_start + chunk_len);
                        let end = self.midi_step(pos, cap_end);
                        let until = pos + self.next_span(end - pos, bpm);
                        if let Some(stage) = &mut decimator {
                            let [bl, br] = stage.band(chunk_len);
                            let rel_s = (pos - chunk_start) * factor;
                            let rel_e = (until - chunk_start) * factor;
                            self.render_segment(&mut bl[rel_s..rel_e], &mut br[rel_s..rel_e], bpm);
                        } else {
                            let (l, r) = ctx.outputs.split_at_mut(1);
                            self.render_segment(&mut l[0][pos..until], &mut r[0][pos..until], bpm);
                        }
                        pos = until;
                    }
                }
            }
        });
        self.midi.clear();
        if let Some(stage) = &mut decimator {
            flush_decimator(
                stage,
                &mut self.remaining,
                chunk_start,
                chunk_len,
                ctx.outputs,
            );
        }
        self.decimator = decimator;
    }

    fn reset(&mut self) {
        self.midi.reset();
        self.arp = Default::default();
        if let Some(stage) = &mut self.decimator {
            stage.reset();
        }
        self.remaining = 0;
        self.pool
            .clear_with(|voice| voice.reset_preserving_cursors(self.sample_rate));
        self.mono_slot = None;
        self.held_count = 0;
        self.note_sequence = 0;
        self.input_channel = SCORE;
        self.snap_smoothers();
    }

    fn tail_frames(&self) -> u64 {
        if self.pool.active_count() == 0 && !self.arp.pending() {
            return self.remaining;
        }
        let factor = self.config.factor as f64;
        let declick_host = ((self.sample_rate * 0.0015).ceil() / factor).ceil() as u64;
        let env_host =
            ((self.values[p::AMP_ATTACK] + self.values[p::AMP_DECAY] + self.values[p::AMP_RELEASE])
                * self.sample_rate
                / factor) as u64;
        env_host.max(declick_host) + 2 + 2 * self.latency_frames()
    }

    fn initial_parameters_applied(&self) -> bool {
        true
    }

    fn latency_frames(&self) -> u64 {
        self.decimator.as_ref().map_or(0, Decimator::latency)
    }
}
