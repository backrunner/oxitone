use super::*;
use crate::visualizer::spectrogram::COLUMNS;

fn stereo_tone() -> Vec<f32> {
    (0..4800)
        .flat_map(|i| {
            let phase = i as f32 * std::f32::consts::TAU / 48.;
            [phase.sin() * 0.2, phase.cos() * 0.2]
        })
        .collect()
}

#[test]
fn a_full_window_of_silence_does_not_qualify_as_a_signal() {
    let mut fft = FftScratch::default();
    let mut spectrum = SpectrumState::default();
    let mut osc = OscilloscopeState::default();
    let mut vectors = VectorscopeState::new(48_000);
    let mut spectrogram = SpectrogramState::default();
    let mut loudness = LoudnessState::new(48000);
    let silent = vec![0.; 9600];
    let p = Params::from_effect(None);
    spectrum.push(&silent, 48000., &mut fft, &p);
    osc.push(&silent, 48000.);
    vectors.push(&silent);
    for _ in 0..COLUMNS * 2 {
        spectrogram.push(&silent[..1920], 48000., &mut fft, &p);
        loudness.push(&silent, 48000);
    }
    for state in [
        AnalyzerState::Spectrum(spectrum),
        AnalyzerState::Oscilloscope(osc),
        AnalyzerState::Vectorscope(vectors),
        AnalyzerState::Spectrogram(spectrogram),
        AnalyzerState::Loudness(Box::new(loudness)),
    ] {
        assert!(!state.ready_for_capture());
    }
}

#[test]
fn rolling_displays_need_the_entire_visible_history() {
    let samples = stereo_tone();
    let mut fft = FftScratch::default();
    let mut spectrogram = AnalyzerState::Spectrogram(SpectrogramState::default());
    let mut loudness = AnalyzerState::Loudness(Box::new(LoudnessState::new(48000)));
    for tick in 1..=COLUMNS * 2 {
        if let AnalyzerState::Spectrogram(s) = &mut spectrogram {
            s.push(
                &samples[..1920],
                48000.,
                &mut fft,
                &Params::from_effect(None),
            );
        }
        assert_eq!(spectrogram.ready_for_capture(), tick == COLUMNS * 2);
    }
    for hop in 1..=81 {
        if let AnalyzerState::Loudness(s) = &mut loudness {
            s.push(&samples, 48000);
        }
        // Short-term measurement first exists at 3 s. We need 50 such hops on screen.
        assert_eq!(loudness.ready_for_capture(), hop >= 79);
    }
}
