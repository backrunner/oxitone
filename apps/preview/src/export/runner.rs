//! Background multi-format audio render task used by the GPUI Export modal.
use crate::{
    app::preview::Preview, engine::runtime::plugins::LoadedPlugins, export::state::ExportSource,
};
use gpui::Context;
use oxitone_core::wire::{AllowPlugins, ProjectSnapshot};
use oxitone_render::{render_audio, RenderOptions, RenderReport, SampleStore};
use std::path::PathBuf;

pub struct ExportJob {
    pub snapshot: ProjectSnapshot,
    pub source: ExportSource,
    pub options: RenderOptions,
    working: Option<PathBuf>,
}

pub fn run(job: ExportJob) -> Result<RenderReport, String> {
    super::destination::check_output(
        &job.options.path,
        job.working.as_deref(),
        job.options.if_exists,
    )?;
    if job.options.stems == oxitone_render::StemMode::None {
        let expected = super::state::format_extension(
            job.options
                .format
                .unwrap_or(oxitone_core::wire::AudioExportFormat::Wav),
        );
        if !job
            .options
            .path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(expected))
        {
            return Err(format!("Use a .{expected} filename for this format."));
        }
    }
    let load_builtins = job.source.load_builtins.unwrap_or(true);
    let (registry, _loaded, _libraries) = LoadedPlugins::load(
        job.source.plugins,
        job.source.oxp_plugins,
        job.source.vst3_plugins,
        job.source.allow_plugins.unwrap_or(AllowPlugins::SignedOnly),
        load_builtins,
    )
    .map_err(|e| e.to_string())?;
    let mut options = job.options;
    if !load_builtins && registry.lookup("oxitone.limiter", "1.0.0").is_none() {
        options.master_limiter = false;
    }
    let base =
        (!job.source.asset_base_dir.is_empty()).then(|| PathBuf::from(&job.source.asset_base_dir));
    let store = SampleStore::new(base);
    render_audio(&job.snapshot, &registry, &store, &options).map_err(|e| e.to_string())
}

impl Preview {
    pub fn start_export(&mut self, cx: &mut Context<Self>) {
        if self.document.export.running || !self.document.export.open || !self.prepare_export(cx) {
            return;
        }
        let Some(project) = &self.project else {
            return;
        };
        self.document.export.running = true;
        self.document.export.commit_path_edit(cx);
        self.document.export.error = None;
        self.document.export.report = None;
        let job = ExportJob {
            snapshot: project.snapshot.clone(),
            source: project.export_source.clone(),
            options: self.document.export.to_render_options(),
            working: self.archive_location().map(|(_, root)| root),
        };
        self.document.export.replace_target = None;
        let task = cx.background_executor().spawn(async move { run(job) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.document.export.running = false;
                match result {
                    Ok(report) => this.document.export.report = Some(report),
                    Err(err) => this.document.export.error = Some(err),
                }
                cx.notify();
            });
        })
        .detach();
    }
}
