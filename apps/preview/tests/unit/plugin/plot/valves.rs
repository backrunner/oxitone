use super::heat;

#[test]
fn valves_idle_warm_and_brighten_with_drive_and_level() {
    let idle = heat(0., -48.);
    assert!(idle > 0.2);
    assert!(heat(1., -48.) > idle && heat(0., -12.) > idle);
    assert!(heat(1., 6.) <= 1.);
}
