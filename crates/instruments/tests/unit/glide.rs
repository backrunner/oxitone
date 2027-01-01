use super::*;

#[test]
fn glides_arrive_exactly_and_zero_time_jumps() {
    for note in [72, 48] {
        let mut glide = Glide::new(60.);
        assert!(!glide.move_to(note, 100.));
        assert_eq!(glide.pitch(), 60.);
        let halfway = 60. + (f64::from(note) - 60.) / 2.;
        assert!((glide.pitch_after(50.) - halfway).abs() < 1e-12);
        glide.advance(64);
        glide.advance(64);
        assert_eq!(glide.pitch(), f64::from(note));
        assert!(glide.move_to(50, 0.));
        assert_eq!((glide.pitch(), glide.pitch_after(9.)), (50., 50.));
    }
}
