//! Perspective table of source cycles with a full-resolution, continuously moving play plane.
//! The shaded ribbons connect adjacent samples of the actual morph bank.
use super::{
    graph::paint::area,
    visuals::{beam, grid, trace},
};
use crate::{
    app::preview::alpha,
    ui::theme::{mix, Theme},
};
use gpui::*;

fn project(x: f32, value: f32, z: f32) -> (f32, f32) {
    (
        0.038 + x * (0.765 - 0.047 * z) + z * 0.20,
        0.736 - z * 0.47 - value.clamp(-1.15, 1.15) * (0.193 - 0.018 * z) - x * 0.034,
    )
}

pub(super) fn table(
    at: Bounds<Pixels>,
    selected: &[f32],
    layers: &[Vec<f32>],
    position: f32,
    theme: Theme,
    window: &mut Window,
) {
    let stacked = !layers.is_empty();
    if stacked {
        let depth = (layers.len() - 1) as f32;
        let screen = |(x, y): (f32, f32)| at.origin + point(at.size.width * x, at.size.height * y);
        // The projected floor and the selected section use identical coordinates.
        let mut floor = PathBuilder::fill();
        floor.move_to(screen(project(0., -1., 0.)));
        for (u, v) in [(0., 1.), (1., 1.), (1., 0.)] {
            floor.line_to(screen(project(u, -1., v)));
        }
        floor.close();
        if let Ok(path) = floor.build() {
            window.paint_path(path, alpha(theme.accent, 0.045));
        }
        // A faint floor grid follows the same projection as the displayed bank.
        for i in 0..=8 {
            let x = i as f32 / 8.;
            trace(
                at,
                [project(x, -1., 0.), project(x, -1., 1.)].into_iter(),
                alpha(theme.faint, 0.20).into(),
                1.,
                window,
            );
        }
        for (i, samples) in layers.iter().enumerate().rev() {
            let z = i as f32 / depth;
            let color = mix(theme.accent, theme.secondary, 0.15 + 0.85 * z);
            let slice = |index: usize| project(index as f32 / 256., samples[index], z);
            let mut ribbon = PathBuilder::fill();
            ribbon.move_to(screen(slice(0)));
            for j in (2..=256).step_by(2) {
                ribbon.line_to(screen(slice(j)));
            }
            if let Some(back) = layers.get(i + 1) {
                let behind = |j: usize| project(j as f32 / 256., back[j], z + 1. / depth);
                for j in (0..=256).rev().step_by(2) {
                    ribbon.line_to(screen(behind(j)));
                }
                ribbon.close();
                if let Ok(ribbon) = ribbon.build() {
                    window.paint_path(
                        ribbon,
                        linear_gradient(
                            165.,
                            linear_color_stop(alpha(color, 0.32 - 0.12 * z), 0.),
                            linear_color_stop(alpha(color, 0.07), 1.),
                        ),
                    );
                }
                let mut mesh = PathBuilder::stroke(px(0.85));
                for j in (0..=256).step_by(16) {
                    mesh.move_to(screen(behind(j)));
                    mesh.line_to(screen(slice(j)));
                }
                if let Ok(mesh) = mesh.build() {
                    window.paint_path(mesh, alpha(color, 0.20));
                }
            }
            trace(
                at,
                (0..=256).step_by(2).map(slice),
                alpha(color, 0.77 - 0.4 * z).into(),
                1.25,
                window,
            );
        }
    } else {
        grid(at, theme, window);
    }

    let points: Vec<_> = selected
        .iter()
        .enumerate()
        .map(|(i, &y)| {
            let x = i as f32 / 256.;
            if stacked {
                project(x, y, position)
            } else {
                (0.025 + x * 0.95, 0.5 - y.clamp(-1.15, 1.15) * 0.4)
            }
        })
        .collect();
    if stacked {
        let screen = |(x, y): (f32, f32)| at.origin + point(at.size.width * x, at.size.height * y);
        let mut face = PathBuilder::fill();
        face.move_to(screen(project(0., -1., position)));
        for &p in &points {
            face.line_to(screen(p));
        }
        face.line_to(screen(project(1., -1., position)));
        face.close();
        if let Ok(path) = face.build() {
            window.paint_path(
                path,
                linear_gradient(
                    180.,
                    linear_color_stop(alpha(theme.accent, 0.38), 0.),
                    linear_color_stop(alpha(theme.accent, 0.035), 1.),
                ),
            );
        }
        trace(
            at,
            [project(0., -1., position), project(1., -1., position)].into_iter(),
            alpha(theme.accent, 0.48).into(),
            1.,
            window,
        );
    } else {
        area(at, &points, 0.5, alpha(theme.accent, 0.18), window);
    }
    // A dark outline separates the play plane from the slices it passes through.
    trace(
        at,
        points.iter().copied(),
        alpha(theme.scope, 0.8).into(),
        4.2,
        window,
    );
    beam(at, points.iter().copied(), theme.accent, 2.2, window);
}
