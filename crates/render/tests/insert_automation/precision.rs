//! Null and identity checks for insert sums on every owner.
use super::*;

fn insert(s: &mut ProjectSnapshot) -> &mut oxitone_core::wire::EffectRef {
    s.channels[0]
        .effect_chain
        .iter_mut()
        .chain(s.mixer_channels.iter_mut().flat_map(|bus| &mut bus.inserts))
        .next()
        .unwrap()
}

#[test]
fn neutral_insert_is_transparent_through_a_static_mix_and_a_bypass_fade() {
    for owner in OWNERS {
        let mut s = snapshot(owner);
        let inverted = render(&mut graph(&s), 1024);
        let effect = insert(&mut s);
        effect.parameters.clear();
        effect.mix = Some(0.37);
        let mut g = graph(&s);
        g.enqueue_parameter(&event(owner, "insert.0.bypass", 1., 300))
            .unwrap();
        g.enqueue_parameter(&event(owner, "insert.0.bypass", 0., 600))
            .unwrap();
        g.enqueue_parameter(&event(owner, "insert.0.mix", 0.91, 735))
            .unwrap();
        for (i, (wet, dry)) in render(&mut g, 1024).into_iter().zip(inverted).enumerate() {
            assert_eq!(wet, -dry, "{owner} at {i}");
        }
    }
}

#[test]
fn almost_full_mix_does_not_take_the_full_wet_fast_path() {
    // Halfway between 1 and its f32 predecessor. Rounding mix early
    // would select the fast path, losing the dry component entirely.
    let mix = 1. - 2.0f64.powi(-25);
    assert_eq!(mix as f32, 1.);
    for owner in OWNERS {
        let mut s = snapshot(owner);
        let inverted = render(&mut graph(&s), 1024);
        insert(&mut s).mix = Some(mix);
        let blended = render(&mut graph(&s), 1024);
        assert!(inverted != blended, "{owner} took the full-wet path");
        for (i, (wet, reference)) in blended.into_iter().zip(inverted).enumerate() {
            let expected = f64::from(reference) * (2. * mix - 1.);
            assert_eq!(wet, expected as f32, "{owner} at {i}");
        }
    }
}

#[test]
fn opposite_polarity_insert_keeps_residuals_of_a_near_null() {
    for owner in OWNERS {
        let mut s = snapshot(owner);
        let inverted = render(&mut graph(&s), 1024);
        assert!(inverted.iter().any(|v| v.abs() > 1e-3));
        let delta = 2.0f64.powi(-26);
        insert(&mut s).mix = Some(0.5 + delta);
        let mut g = graph(&s);
        g.enqueue_parameter(&event(owner, "insert.0.mix", 0.5, 300))
            .unwrap();
        g.enqueue_parameter(&event(owner, "insert.0.mix", 0.5 - delta, 600))
            .unwrap();
        for (i, (wet, reference)) in render(&mut g, 1024).into_iter().zip(inverted).enumerate() {
            // These changes are within the smoother's snap threshold.
            let scale = match i {
                0..300 => 2. * delta,
                300..600 => 0.,
                _ => -2. * delta,
            };
            assert_eq!(wet, reference * scale as f32, "{owner} at {i}");
        }
    }
}
