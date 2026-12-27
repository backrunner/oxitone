use super::*;

#[cfg(feature = "decode-ogg")]
use {crate::decode_bytes, oxitone_core::wire::SampleFormat, std::f64::consts::TAU};

fn encode(planes: &[&[f32]], rate: u32, quality: f32, block: usize) -> Vec<u8> {
    let mut writer = VorbisWriter::new(Vec::new(), rate, planes.len(), quality, 19).unwrap();
    for start in (0..planes[0].len()).step_by(block) {
        let end = (start + block).min(planes[0].len());
        let slices: Vec<_> = planes.iter().map(|p| &p[start..end]).collect();
        writer.write_planar(&slices).unwrap();
    }
    writer.finish().unwrap()
}

#[test]
fn short_stream_separates_preroll_and_preserves_eos() {
    for frames in [1, 127, 128, 129, 255, 256, 257, 8000] {
        let pcm = vec![0.0; frames];
        let bytes = encode(&[&pcm], 8000, 0.4, 128);
        let mut reader = PacketReader::new(Cursor::new(&bytes));
        let mut index = 0;
        let mut eos = None;
        while let Some(packet) = reader.read_packet().unwrap() {
            assert_eq!(packet.stream_serial(), 19);
            if index == 3 {
                assert!(packet.last_in_page());
                assert!(!packet.last_in_stream());
                assert_eq!(packet.absgp_page(), 0);
            }
            if packet.last_in_stream() {
                eos = Some(packet.absgp_page());
            }
            index += 1;
        }
        assert_eq!(eos, Some(frames as u64));
        #[cfg(feature = "decode-ogg")]
        {
            let decoded = decode_bytes(&bytes, SampleFormat::Ogg).unwrap();
            assert_eq!(decoded.frames(), frames as u64);
            assert_eq!(decoded.channels.len(), 1);
            assert!(decoded.channels[0].iter().all(|&v| v == 0.0));
        }
    }
}

#[cfg(feature = "decode-ogg")]
fn tone(rate: u32, hz: f64) -> Vec<f32> {
    (0..rate)
        .map(|i| {
            if i.abs_diff(rate / 10) < 3 || i.abs_diff(9 * rate / 10) < 3 {
                0.5
            } else {
                (0.25 * (TAU * hz * f64::from(i) / f64::from(rate)).sin()) as f32
            }
        })
        .collect()
}

#[cfg(feature = "decode-ogg")]
#[test]
fn low_rates_preserve_both_fundamentals_without_spurious_peaks() {
    for (rate, quality) in [
        (8000, -0.2),
        (8000, 0.0),
        (8000, 0.4),
        (8000, 0.5),
        (11_025, 0.4),
        (12_000, 0.5),
        (32_000, 0.0),
    ] {
        let frequencies = [998.0, 1592.0];
        let [l, r] = frequencies.map(|hz| tone(rate, hz));
        let bytes = encode(&[&l, &r], rate, quality, 137);
        let decoded = decode_bytes(&bytes, SampleFormat::Ogg).unwrap();
        assert_eq!(decoded.sample_rate, rate);
        assert_eq!(decoded.frames(), u64::from(rate));
        assert_eq!(decoded.channels.len(), 2);
        for (c, samples) in decoded.channels.iter().enumerate() {
            let amplitude = |hz: f64| {
                let length = samples.len() / 2;
                let (mut re, mut im) = (0.0, 0.0);
                for n in 0..length {
                    let w = 1.0 - (TAU * n as f64 / length as f64).cos();
                    let x = f64::from(samples[n + length / 2]) * w;
                    let (sin, cos) = (TAU * hz * n as f64 / f64::from(rate)).sin_cos();
                    im += x * sin;
                    re += x * cos;
                }
                2.0 * re.hypot(im) / length as f64
            };
            let wanted = amplitude(frequencies[c]);
            let leak = amplitude(frequencies[1 - c]);
            assert!(
                (0.23..0.27).contains(&wanted),
                "{rate}/{quality} ch{c}: {wanted}"
            );
            assert!(leak < 0.003, "{rate}/{quality} ch{c}: {leak}");
            assert!(samples.iter().all(|v| v.abs() < 1.0));
        }
    }
}

#[cfg(feature = "decode-ogg")]
#[test]
fn streaming_is_bounded_and_independent_of_caller_block_size() {
    let [l, r] = [998.0, 1592.0].map(|hz| tone(48_000, hz));
    let mut writer = VorbisWriter::new(Vec::new(), 48_000, 2, 1.0, 19).unwrap();
    for (l, r) in l.chunks(128).zip(r.chunks(128)) {
        writer.write_planar(&[l, r]).unwrap();
    }
    assert!(
        writer.sink.starts_with(b"OggS"),
        "pages must be emitted before finish"
    );
    let streamed = writer.finish().unwrap();
    assert_eq!(streamed, encode(&[&l, &r], 48_000, 1.0, l.len()));
    assert_eq!(
        decode_bytes(&streamed, SampleFormat::Ogg).unwrap().frames(),
        48_000
    );
}

#[test]
fn validates_input_and_reports_late_writer_errors() {
    struct FailFlush;
    impl Write for FailFlush {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::other("flush failed"))
        }
    }
    for quality in [f32::NAN, -0.21, 1.01] {
        assert!(VorbisWriter::new(io::sink(), 48_000, 2, quality, 20).is_err());
    }
    let mut writer = VorbisWriter::new(FailFlush, 48_000, 2, 0.5, 20).unwrap();
    assert!(writer.write_planar(&[]).is_err());
    assert!(writer.write_planar(&[&[0.1], &[]]).is_err());
    writer.write_planar(&[&[0.1], &[0.2]]).unwrap();
    assert_eq!(writer.finish().err().unwrap().to_string(), "flush failed");
}
