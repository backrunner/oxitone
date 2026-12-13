//! Hierarchical 2 / 4 / 12 (Suno) / 16 (+Drum Kit) pure-Rust Metal stem separator with exact 48 kHz mix conservation.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::apportion::{
    add_waves, apportion_on_anchor, batch_resample_to_orig, make_stem, resample_single_to_orig,
    subtract_mix,
};
use super::chunking::{chunked_separate, rms_dbfs, SILENT_RMS_DBFS};
use super::roformer_forward::BsRoformerMetal;
use super::taxonomy::{
    active_mega_instruments, StemMode, ANCHOR_4_INSTRUMENTS, DRUM_KIT_GROUPS, OTHER_MELODIC_GROUPS,
    SUNO_12_ORDER, SUNO_16_ORDER, VOCAL_GROUPS,
};
use crate::metal::dsp_ops::gpu_resample_rational;
use crate::metal::{MetalContext, StemError, StemResult};

#[derive(Debug, Clone)]
pub struct SeparatedStem {
    pub name: String,
    /// Non-interleaved stereo `[2, samples]` (`len == 2 * samples`).
    pub pcm_stereo_ch_first: Vec<f32>,
    pub rms_dbfs: f64,
}

fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

pub struct HierarchicalRoFormerSeparator {
    models_dir: PathBuf,
    ctx: Option<MetalContext>,
    anchor4: Option<BsRoformerMetal>,
    mega: Option<BsRoformerMetal>,
    mega_instruments: Vec<&'static str>,
}

impl HierarchicalRoFormerSeparator {
    pub fn new(models_dir: impl Into<PathBuf>) -> Self {
        Self {
            models_dir: models_dir.into(),
            ctx: None,
            anchor4: None,
            mega: None,
            mega_instruments: active_mega_instruments(),
        }
    }

    pub fn unload(&mut self) {
        self.anchor4 = None;
        self.mega = None;
    }

    pub fn models_dir(&self) -> &Path {
        &self.models_dir
    }

    fn ensure_anchor4(&mut self) -> StemResult<()> {
        if self.ctx.is_none() {
            self.ctx = Some(MetalContext::new()?);
        }
        if self.anchor4.is_none() {
            let path = self
                .models_dir
                .join("stems-mlx")
                .join("anchor_4stem_fp16.safetensors");
            if !path.is_file() {
                return Err(StemError::Weights(format!(
                    "Missing 4-stem anchor weights at {}. Run `oxitone-acemusic-mlx setup`.",
                    path.display()
                )));
            }
            let ctx = self.ctx.as_ref().unwrap();
            self.anchor4 = Some(BsRoformerMetal::load(
                ctx,
                &path,
                384,
                8,
                ANCHOR_4_INSTRUMENTS.len(),
                441,
            )?);
        }
        Ok(())
    }

    fn ensure_mega(&mut self) -> StemResult<()> {
        if self.ctx.is_none() {
            self.ctx = Some(MetalContext::new()?);
        }
        if self.mega.is_none() {
            let path = self
                .models_dir
                .join("stems-mlx")
                .join("mega_suno_fp16.safetensors");
            if !path.is_file() {
                return Err(StemError::Weights(format!(
                    "Missing Mega-53 pruned weights at {}. Run `oxitone-acemusic-mlx setup`.",
                    path.display()
                )));
            }
            let ctx = self.ctx.as_ref().unwrap();
            self.mega = Some(BsRoformerMetal::load(
                ctx,
                &path,
                256,
                12,
                self.mega_instruments.len(),
                512,
            )?);
        }
        Ok(())
    }

    /// Separate non-interleaved stereo `mix_stereo_ch_first` `[2, orig_samples]` into ordered phase-conserving stems.
    #[allow(clippy::too_many_arguments)]
    pub fn separate(
        &mut self,
        mix_stereo_ch_first: &[f32],
        orig_samples: usize,
        sample_rate: u32,
        mode: StemMode,
        prune_silent: bool,
        preserve_mix_residual: bool,
        mut on_progress: Option<&mut dyn FnMut(&str)>,
        is_cancelled: Option<&dyn Fn() -> bool>,
    ) -> StemResult<Vec<SeparatedStem>> {
        assert_eq!(mix_stereo_ch_first.len(), 2 * orig_samples);
        self.ensure_anchor4()?;

        let (audio_44k, len_44k, up_to_orig, down_to_orig) = {
            let ctx = self.ctx.as_ref().unwrap();
            if sample_rate == 48_000 {
                let l44 = (((orig_samples as f64) * 147.0 / 160.0).round() as usize).max(2048);
                let res = gpu_resample_rational(
                    ctx,
                    mix_stereo_ch_first,
                    2,
                    orig_samples,
                    147,
                    160,
                    Some(l44),
                )?;
                (res, l44, 160usize, 147usize)
            } else if sample_rate == 44_100 {
                (mix_stereo_ch_first.to_vec(), orig_samples, 1usize, 1usize)
            } else {
                let g = gcd_u32(44_100, sample_rate);
                let up = ((44_100 / g) as usize).min(320);
                let down = ((sample_rate / g) as usize).min(320);
                let l44 = (((orig_samples as f64) * 44_100.0 / (sample_rate as f64)).round()
                    as usize)
                    .max(2048);
                let res = gpu_resample_rational(
                    ctx,
                    mix_stereo_ch_first,
                    2,
                    orig_samples,
                    up,
                    down,
                    Some(l44),
                )?;
                (res, l44, down, up)
            }
        };

        if let Some(cb) = on_progress.as_mut() {
            cb(&format!("Stage 1/2 Anchor Stems ({})", mode.as_str()));
        }
        let anchors_44k = {
            let ctx = self.ctx.as_ref().unwrap();
            let anchor_model = self.anchor4.as_mut().unwrap();
            let mut stage1_prog = |c: usize, t: usize| {
                if let Some(cb) = on_progress.as_mut() {
                    cb(&format!(
                        "Stage 1/2 Anchor RoFormer {}%",
                        (100 * c) / t.max(1)
                    ));
                }
            };
            chunked_separate(
                ctx,
                anchor_model,
                &audio_44k,
                len_44k,
                485_100,
                2,
                None,
                None,
                Some(&mut stage1_prog),
                is_cancelled,
            )?
        };
        let (drums_44k, bass_44k, other_44k, vocals_44k) = (
            &anchors_44k[0],
            &anchors_44k[1],
            &anchors_44k[2],
            &anchors_44k[3],
        );

        if mode == StemMode::TwoStem {
            let ctx = self.ctx.as_ref().unwrap();
            let v_out = resample_single_to_orig(
                ctx,
                vocals_44k,
                len_44k,
                orig_samples,
                sample_rate,
                up_to_orig,
                down_to_orig,
            )?;
            let i_out = if preserve_mix_residual {
                subtract_mix(mix_stereo_ch_first, &[&v_out])
            } else {
                let sum_44k = add_waves(&[drums_44k, bass_44k, other_44k]);
                resample_single_to_orig(
                    ctx,
                    &sum_44k,
                    len_44k,
                    orig_samples,
                    sample_rate,
                    up_to_orig,
                    down_to_orig,
                )?
            };
            return Ok(vec![
                make_stem("Vocals", v_out),
                make_stem("Instrumental", i_out),
            ]);
        }

        if mode == StemMode::FourStem {
            let ctx = self.ctx.as_ref().unwrap();
            let mut batch_in = vec![
                ("Vocals", vocals_44k.as_slice()),
                ("Drums", drums_44k.as_slice()),
                ("Bass", bass_44k.as_slice()),
            ];
            if !preserve_mix_residual {
                batch_in.push(("Other", other_44k.as_slice()));
            }
            let mut map = batch_resample_to_orig(
                ctx,
                &batch_in,
                len_44k,
                orig_samples,
                sample_rate,
                up_to_orig,
                down_to_orig,
            )?;
            let (v_out, d_out, b_out) = (
                map.remove("Vocals").unwrap(),
                map.remove("Drums").unwrap(),
                map.remove("Bass").unwrap(),
            );
            let o_out = if preserve_mix_residual {
                subtract_mix(mix_stereo_ch_first, &[&v_out, &d_out, &b_out])
            } else {
                map.remove("Other").unwrap()
            };
            return Ok(vec![
                make_stem("Vocals", v_out),
                make_stem("Drums", d_out),
                make_stem("Bass", b_out),
                make_stem("Other", o_out),
            ]);
        }

        self.ensure_mega()?;
        let include_drum_kit = mode == StemMode::SixteenStem;
        let inst_to_idx: HashMap<&str, usize> = self
            .mega_instruments
            .iter()
            .enumerate()
            .map(|(i, &n)| (n, i))
            .collect();

        let mut needed_groups: Vec<(&'static str, Vec<usize>)> = Vec::new();
        for &(g_name, members) in VOCAL_GROUPS {
            needed_groups.push((g_name, members.iter().map(|m| inst_to_idx[m]).collect()));
        }
        if include_drum_kit {
            for &(g_name, members) in DRUM_KIT_GROUPS {
                needed_groups.push((g_name, members.iter().map(|m| inst_to_idx[m]).collect()));
            }
        }
        for &(g_name, members) in OTHER_MELODIC_GROUPS {
            needed_groups.push((g_name, members.iter().map(|m| inst_to_idx[m]).collect()));
        }

        let mut active_flat: Vec<usize> = Vec::new();
        for (_name, idxs) in &needed_groups {
            for &i in idxs {
                if !active_flat.contains(&i) {
                    active_flat.push(i);
                }
            }
        }
        let flat_lookup: HashMap<usize, usize> = active_flat
            .iter()
            .enumerate()
            .map(|(loc, &orig)| (orig, loc))
            .collect();
        let fold_local: Vec<Vec<usize>> = needed_groups
            .iter()
            .map(|(_, idxs)| idxs.iter().map(|i| flat_lookup[i]).collect())
            .collect();

        if let Some(cb) = on_progress.as_mut() {
            cb(&format!("Stage 2/2 Granular {} RoFormer", mode.as_str()));
        }
        let raw_grouped_44k = {
            let ctx = self.ctx.as_ref().unwrap();
            let mega_model = self.mega.as_mut().unwrap();
            let mut stage2_prog = |c: usize, t: usize| {
                if let Some(cb) = on_progress.as_mut() {
                    cb(&format!(
                        "Stage 2/2 {} RoFormer {}%",
                        mode.as_str(),
                        (100 * c) / t.max(1)
                    ));
                }
            };
            chunked_separate(
                ctx,
                mega_model,
                &audio_44k,
                len_44k,
                441_000,
                2,
                Some(&active_flat),
                Some(&fold_local),
                Some(&mut stage2_prog),
                is_cancelled,
            )?
        };

        let by_name_44k: HashMap<&'static str, Vec<f32>> = needed_groups
            .iter()
            .zip(raw_grouped_44k)
            .map(|((n, _), w)| (*n, w))
            .collect();
        let ctx = self.ctx.as_ref().unwrap();
        let (mut vocal_parts, vocal_rem) = apportion_on_anchor(
            ctx,
            vocals_44k,
            &by_name_44k,
            &["Lead Vocals", "Backing Vocals"],
            len_44k,
        )?;
        let mut stems_44k: HashMap<&'static str, Vec<f32>> = HashMap::new();
        stems_44k.insert("Lead Vocals", vocal_parts.remove("Lead Vocals").unwrap());
        stems_44k.insert(
            "Backing Vocals",
            add_waves(&[&vocal_parts.remove("Backing Vocals").unwrap(), &vocal_rem]),
        );
        stems_44k.insert("Bass", bass_44k.clone());

        if include_drum_kit {
            let kit_names: Vec<&'static str> = DRUM_KIT_GROUPS.iter().map(|(n, _)| *n).collect();
            let (kit_parts, cymbals_44k) =
                apportion_on_anchor(ctx, drums_44k, &by_name_44k, &kit_names, len_44k)?;
            stems_44k.extend(kit_parts);
            stems_44k.insert("Cymbals", cymbals_44k);
        } else {
            stems_44k.insert("Drums", drums_44k.clone());
        }

        let melodic_names: Vec<&'static str> =
            OTHER_MELODIC_GROUPS.iter().map(|(n, _)| *n).collect();
        let (melodic_parts, other_rem_44k) =
            apportion_on_anchor(ctx, other_44k, &by_name_44k, &melodic_names, len_44k)?;
        stems_44k.extend(melodic_parts);
        if !preserve_mix_residual {
            stems_44k.insert("__other_rem__", other_rem_44k);
        }

        let batch_refs: Vec<(&'static str, &[f32])> =
            stems_44k.iter().map(|(&k, v)| (k, v.as_slice())).collect();
        let mut stems_orig = batch_resample_to_orig(
            ctx,
            &batch_refs,
            len_44k,
            orig_samples,
            sample_rate,
            up_to_orig,
            down_to_orig,
        )?;

        let order = if include_drum_kit {
            SUNO_16_ORDER
        } else {
            SUNO_12_ORDER
        };
        let mut active_stems: Vec<SeparatedStem> = Vec::with_capacity(order.len());
        let mut summed_non_fx = vec![0.0_f32; 2 * orig_samples];

        for &stem_name in order {
            if stem_name == "FX / Other" {
                continue;
            }
            let wav = stems_orig.remove(stem_name).unwrap();
            let db = rms_dbfs(&wav);
            if prune_silent && db < SILENT_RMS_DBFS {
                continue;
            }
            for (acc, &v) in summed_non_fx.iter_mut().zip(wav.iter()) {
                *acc += v;
            }
            active_stems.push(SeparatedStem {
                name: stem_name.to_string(),
                pcm_stereo_ch_first: wav,
                rms_dbfs: db,
            });
        }

        let fx_other = if preserve_mix_residual {
            subtract_mix(mix_stereo_ch_first, &[&summed_non_fx])
        } else {
            stems_orig.remove("__other_rem__").unwrap()
        };
        let fx_db = rms_dbfs(&fx_other);
        if !prune_silent || fx_db >= SILENT_RMS_DBFS || active_stems.is_empty() {
            active_stems.push(SeparatedStem {
                name: "FX / Other".into(),
                pcm_stereo_ch_first: fx_other,
                rms_dbfs: fx_db,
            });
        } else if preserve_mix_residual {
            if let Some(last) = active_stems.last_mut() {
                for (dst, &r) in last.pcm_stereo_ch_first.iter_mut().zip(fx_other.iter()) {
                    *dst += r;
                }
                last.rms_dbfs = rms_dbfs(&last.pcm_stereo_ch_first);
            }
        }
        Ok(active_stems)
    }
}
