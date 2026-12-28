//! Options for the realtime soak workload. A simulated rate always selects
//! the no-device backend, including when --simulated is omitted.

use oxitone_bench::common::SAMPLE_RATE;
use oxitone_render::realtime::JitterConfig;
use std::path::PathBuf;

pub(super) struct Args {
    pub(super) seconds: u64,
    pub(super) tracks: usize,
    pub(super) simulated_rate: Option<f64>,
    pub(super) metronome: bool,
    pub(super) jitter: Option<JitterConfig>,
    pub(super) out: Option<PathBuf>,
    pub(super) plugin: Option<PathBuf>,
    pub(super) plugin_manifest: Option<PathBuf>,
}

pub(super) fn parse_args(mut argv: impl Iterator<Item = String>) -> Args {
    let mut args = Args {
        seconds: 600,
        tracks: 8,
        simulated_rate: None,
        metronome: false,
        jitter: None,
        out: None,
        plugin: None,
        plugin_manifest: None,
    };
    while let Some(arg) = argv.next() {
        match arg.as_str() {
            "--seconds" => args.seconds = argv.next().expect("--seconds value").parse().unwrap(),
            "--tracks" => args.tracks = argv.next().expect("--tracks value").parse().unwrap(),
            "--simulated" => {
                args.simulated_rate.get_or_insert(f64::from(SAMPLE_RATE));
            }
            "--simulated-rate" => {
                let rate: f64 = argv
                    .next()
                    .expect("--simulated-rate value")
                    .parse()
                    .expect("expected Hz");
                assert!(
                    (8_000.0..=384_000.0).contains(&rate),
                    "--simulated-rate expects 8000–384000 Hz"
                );
                args.simulated_rate = Some(rate);
            }
            "--metronome" => args.metronome = true,
            "--jitter" => {
                let spec = argv.next().expect("--jitter p:max:seed");
                let parts: Vec<&str> = spec.split(':').collect();
                assert!(
                    parts.len() == 3,
                    "--jitter expects probability:max_extra:seed"
                );
                args.jitter = Some(JitterConfig {
                    probability: parts[0].parse().unwrap(),
                    max_extra_periods: parts[1].parse().unwrap(),
                    seed: parts[2].parse().unwrap(),
                });
            }
            "--plugin" => args.plugin = Some(PathBuf::from(argv.next().expect("--plugin path"))),
            "--plugin-manifest" => {
                args.plugin_manifest =
                    Some(PathBuf::from(argv.next().expect("--plugin-manifest path")))
            }
            "--out" => args.out = Some(PathBuf::from(argv.next().expect("--out value"))),
            other => panic!("unknown argument {other}"),
        }
    }
    args
}

#[cfg(test)]
#[path = "../../../tests/unit/realtime_soak/args.rs"]
mod tests;
