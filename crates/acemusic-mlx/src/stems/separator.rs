//! Hierarchical 2 / 4 / 12 (Suno) / 16 (+Drum Kit) pure-Rust Metal stem separator with residuals at the input rate.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::apportion::{add_waves, apportion_on_anchor, batch_resample_to_orig};
use super::chunking::chunked_separate;
use super::delivery::{finish_groups, render_anchors};
use super::model_rate::to_model_rate;
use super::roformer_forward::BsRoformerMetal;
use super::taxonomy::{
    active_mega_instruments, GroupPlan, StemMode, ANCHOR_4_INSTRUMENTS, DRUM_KIT_GROUPS,
    OTHER_MELODIC_GROUPS, SUNO_12_ORDER, SUNO_16_ORDER,
};
use crate::metal::{MetalContext, StemError, StemResult};

#[derive(Debug, Clone)]
pub struct SeparatedStem {
    pub name: String,
    /// Non-interleaved stereo `[2, samples]` (`len == 2 * samples`).
    pub pcm_stereo_ch_first: Vec<f32>,
    pub rms_dbfs: f64,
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
        if orig_samples == 0
            || orig_samples.checked_mul(2) != Some(mix_stereo_ch_first.len())
            || sample_rate == 0
            || mix_stereo_ch_first.iter().any(|x| !x.is_finite())
        {
            return Err(StemError::Audio(
                "expected nonempty finite stereo PCM and a positive sample rate".into(),
            ));
        }
        self.ensure_anchor4()?;

        let (audio_44k, len_44k, up_to_orig, down_to_orig) = {
            let ctx = self.ctx.as_ref().unwrap();
            to_model_rate(ctx, mix_stereo_ch_first, orig_samples, sample_rate)?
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
        let anchors: &[Vec<f32>; 4] = anchors_44k
            .as_slice()
            .try_into()
            .map_err(|_| StemError::Audio("expected four separator anchors".into()))?;
        if anchors.iter().any(|v| v.len() != audio_44k.len()) {
            return Err(StemError::Audio("incomplete separator anchor".into()));
        }
        let [drums_44k, bass_44k, other_44k, vocals_44k] = anchors;
        if matches!(mode, StemMode::TwoStem | StemMode::FourStem) {
            return render_anchors(
                self.ctx.as_ref().unwrap(),
                anchors,
                mix_stereo_ch_first,
                len_44k,
                sample_rate,
                (up_to_orig, down_to_orig),
                mode,
                preserve_mix_residual,
            );
        }

        self.ensure_mega()?;
        let include_drum_kit = mode == StemMode::SixteenStem;
        let groups = GroupPlan::new(&self.mega_instruments, mode)?;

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
                Some(&groups.active),
                Some(&groups.folds),
                Some(&mut stage2_prog),
                is_cancelled,
            )?
        };

        if raw_grouped_44k.len() != groups.names.len()
            || raw_grouped_44k.iter().any(|v| v.len() != audio_44k.len())
        {
            return Err(StemError::Audio("incomplete separator groups".into()));
        }
        let by_name_44k = groups.names.into_iter().zip(raw_grouped_44k).collect();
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
        let stems_orig = batch_resample_to_orig(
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
        finish_groups(
            stems_orig,
            order,
            mix_stereo_ch_first,
            prune_silent,
            preserve_mix_residual,
        )
    }
}
