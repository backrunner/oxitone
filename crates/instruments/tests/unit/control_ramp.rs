use super::*;

#[test]
fn a_tick_reaches_its_end_and_the_next_one_continues_from_there() {
    let mut tick = Tick::new();
    let mut ramp = Ramp::fixed(3.);
    assert!(tick.due());
    ramp.aim(tick.left(), 7.);
    tick.begin(4);
    let mut heard = vec![];
    while !tick.due() {
        heard.push(ramp.at(tick.left()));
        tick.advance(1);
    }
    assert_eq!(heard, [3., 4., 5., 6.]);
    assert_eq!(ramp.at(tick.left()), 7.);
}

#[test]
fn an_interrupted_tick_turns_around_without_a_jump() {
    let mut tick = Tick::new();
    let mut ramp = Ramp::fixed(0.);
    ramp.aim(tick.left(), 8.);
    tick.begin(8);
    tick.advance(6);
    tick.interrupt();
    assert!(tick.due());
    ramp.aim(tick.left(), 0.);
    tick.begin(8);
    assert_eq!(ramp.at(tick.left()), 6.);
    assert_eq!(ramp.highest(), 6.);
}

#[test]
fn relative_ramps_add_up_however_the_tick_is_split() {
    let mut tick = Tick::new();
    let mut ramp = Ramp::fixed(200.);
    ramp.aim(tick.left(), 300.);
    tick.begin(32);
    let relative = ramp.relative(&tick);
    let direct: f64 = (1..=32).map(|left| relative.at(f64::from(left))).sum();
    assert!((relative.at(32.) * 300. - 200.).abs() < 1e-9);
    for split in [1, 5, 31] {
        let parts = relative.travel(32, split) + relative.travel(32 - split, 32 - split);
        assert!((parts - direct).abs() < 1e-9, "{split}");
    }
    let still = Ramp::fixed(0.).relative(&tick);
    assert_eq!((still.at(9.), still.travel(9, 5)), (1., 5.));
}
