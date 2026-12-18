//! Opt-in scroll benchmark: pans the arrangement, then the piano roll on the largest Pattern,
//! and times each native redraw.
use crate::{app::preview::Preview, capture::surface::Surface, workspace::layout::DockMode};
use gpui::*;
use std::time::{Duration, Instant};

const WARMUP: usize = 4;
const SWEEP: usize = 40;
const FRAMES: usize = SWEEP * 3;
/// Fitted overview, then a working zoom where most of the timeline is off screen.
const ZOOMS: [Option<f32>; 2] = [None, Some(16.)];
/// Piano roll pixels per beat while sweeping the largest Pattern.
const PIANO_BEAT: f32 = 48.;

pub fn enabled() -> bool {
    std::env::var("OXITONE_PREVIEW_CAPTURE_SCROLL").is_ok_and(|v| v == "1")
}

/// Triangle sweep 0 → 1 → 0 over `SWEEP` steps.
fn sweep(step: usize) -> f32 {
    1. - (2. * (step % SWEEP) as f32 / SWEEP as f32 - 1.).abs()
}

/// Sweeps right, down, then diagonally back, so culled ranges enter and leave the viewport.
fn arrangement(step: usize, this: &mut Preview) {
    let handle = &this.workspace.arrangement;
    let (max, t) = (handle.max_offset(), sweep(step));
    handle.set_offset(match step / SWEEP {
        0 => point(-max.x * t, px(0.)),
        1 => point(px(0.), -max.y * t),
        _ => point(-max.x * t, -max.y * t),
    });
}

/// Sweeps the piano roll horizontally through the whole Pattern.
fn piano(step: usize, this: &mut Preview) {
    if let Some(layout) = this.piano_layout() {
        this.piano
            .set_offset((layout.max_x * sweep(step), layout.scroll_y));
    }
}

async fn frame(
    step: usize,
    scroll: fn(usize, &mut Preview),
    surface: &Surface,
    window: AnyWindowHandle,
    this: &WeakEntity<Preview>,
    cx: &mut AsyncApp,
) -> Duration {
    this.update(cx, |this, cx| {
        scroll(step, this);
        cx.notify();
    })
    .unwrap();
    let _ = cx.update_window(window, |_, window, _| window.refresh());
    let start = Instant::now();
    surface.redraw();
    let elapsed = start.elapsed();
    // Let the drawable return to the pool so presentation does not throttle the next sample.
    cx.background_executor()
        .timer(Duration::from_millis(12))
        .await;
    elapsed
}

async fn measure(
    label: &str,
    scroll: fn(usize, &mut Preview),
    surface: &Surface,
    window: AnyWindowHandle,
    this: &WeakEntity<Preview>,
    cx: &mut AsyncApp,
) {
    for step in 0..WARMUP {
        frame(step, scroll, surface, window, this, cx).await;
    }
    let mut samples = Vec::with_capacity(FRAMES);
    for step in 0..FRAMES {
        let elapsed = frame(step, scroll, surface, window, this, cx).await;
        samples.push(elapsed.as_secs_f64() * 1e3);
    }
    let summary = this
        .update(cx, |this, _| {
            let p = this.project.as_ref().unwrap();
            let notes = this.piano_pattern().map_or(0, |p| p.notes.len());
            let (tracks, clips) = (p.snapshot.tracks.len(), p.snapshot.pattern_clips.len());
            format!(
                "tracks={tracks} clips={clips} zoom={:.2} notes={notes}",
                this.zoom
            )
        })
        .unwrap();
    samples.sort_by(f64::total_cmp);
    let at = |q: f64| samples[((samples.len() - 1) as f64 * q).round() as usize];
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    eprintln!(
        "Playlist scroll benchmark: view={label} {summary} frames={FRAMES} mean={mean:.2}ms \
         p50={:.2}ms p95={:.2}ms p99={:.2}ms max={:.2}ms",
        at(0.5),
        at(0.95),
        at(0.99),
        at(1.),
    );
}

pub async fn run(
    surface: &Surface,
    window: AnyWindowHandle,
    this: &WeakEntity<Preview>,
    cx: &mut AsyncApp,
) {
    // Also exercise the arrangement by itself, independently of the app's default dock.
    let full = std::env::var("OXITONE_PREVIEW_CAPTURE_SCROLL_FULL").as_deref() == Ok("1");
    for zoom in ZOOMS {
        this.update(cx, |this, cx| {
            this.document.patterns_open = false;
            if full {
                this.workspace.dock_open = false;
            }
            if let Some(zoom) = zoom {
                this.zoom = zoom;
            }
            cx.notify();
        })
        .unwrap();
        measure("arrangement", arrangement, surface, window, this, cx).await;
    }
    // Dock the piano roll on the clip whose Pattern has the most notes.
    this.update(cx, |this, cx| {
        let project = this.project.clone().unwrap();
        let notes = |id: &str| {
            let patterns = &project.snapshot.patterns;
            patterns
                .iter()
                .find(|p| p.id == id)
                .map_or(0, |p| p.notes.len())
        };
        let clips = &project.snapshot.pattern_clips;
        this.selected_clip = clips
            .iter()
            .max_by_key(|c| notes(&c.pattern_id))
            .map(|c| c.id.clone());
        this.workspace.dock_open = true;
        this.workspace.dock = DockMode::Piano;
        cx.notify();
    })
    .unwrap();
    // Let the dock lay out and fit before choosing a zoom with most of the Pattern off screen.
    for step in 0..WARMUP {
        frame(step, |_, _| {}, surface, window, this, cx).await;
    }
    this.update(cx, |this, _| this.piano.zoom = PIANO_BEAT / 96.)
        .unwrap();
    measure("piano", piano, surface, window, this, cx).await;
}
