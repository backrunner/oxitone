use super::{partials, Oscillators, Rc, WaveSource};
use crate::plugin::{layout::synth::pages, plot::tests::details};
use oxitone_instruments::wavetable::descriptor;

#[test]
fn plane_reuses_bank_and_previews_until_the_shape_changes() {
    let mut d = details(descriptor().clone());
    let pages = pages();
    let cache = Oscillators::default();
    let mut read = |field: &str, value: f64| {
        d.parameters
            .iter_mut()
            .find(|p| p.spec.id == field)
            .unwrap()
            .value = value;
        let source = pages[0].groups[0]
            .controls
            .iter()
            .find_map(|c| WaveSource::new(c, &d))
            .unwrap();
        let id = "oscA.position";
        let strip = cache.strip(id, &source);
        for (i, cycle) in strip.iter().enumerate() {
            assert_eq!(**cycle, source.cycle(i as f32 / 7.));
        }
        cache.with(id, &source, |bank| {
            let selected = bank.select(&source);
            let expected = source.cycle(source.position as f32);
            assert_eq!(*selected.cycle, expected);
            assert_eq!(selected.bins, Some(partials::amplitudes(&expected)));
            (strip[0].clone(), selected.cycle.clone())
        })
    };
    let (strip, cycle) = read("oscA.bank", 13.);
    let (same, changed) = read("oscA.position", 0.53);
    assert!(Rc::ptr_eq(&strip, &same));
    assert!(!Rc::ptr_eq(&cycle, &changed));
    let (_, unison) = read("oscA.unison", 4.);
    assert!(Rc::ptr_eq(&changed, &unison));
    let (shifted, _) = read("oscA.phase", 0.25);
    assert!(!Rc::ptr_eq(&strip, &shifted));
    let (warped, _) = read("oscA.warpMode", 2.);
    assert!(!Rc::ptr_eq(&shifted, &warped));
    let (amount, _) = read("oscA.warp", 0.5);
    assert!(!Rc::ptr_eq(&warped, &amount));
    assert_eq!(cache.0.borrow().len(), 1);
}

#[test]
fn accepted_sources_do_not_share_cached_pcm_or_frames() {
    let mut d = details(descriptor().clone());
    let pages = pages();
    for amplitude in [0.1, 0.8] {
        d.state = Some(serde_json::json!({"oscA":[vec![amplitude; 16]]}));
        let source = pages[0].groups[0]
            .controls
            .iter()
            .find_map(|c| WaveSource::new(c, &d))
            .unwrap();
        let cache = Oscillators::default();
        let strip = cache.strip("oscA.position", &source);
        assert!(strip[0].iter().all(|&v| v == amplitude as f32));
        cache.with("oscA.position", &source, |bank| {
            assert!(bank.select(&source).bins.is_none())
        });
    }
}
