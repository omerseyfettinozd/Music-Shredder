//! Peak extraction for the stem waveform view.

use std::path::Path;

pub const BUCKETS: usize = 1200;

/// Returns `BUCKETS` (min, max) pairs of the mono-summed signal, plus the
/// duration in seconds. Reads 32-bit float or integer PCM WAV.
pub fn wav_peaks(path: &Path) -> Result<(Vec<(f32, f32)>, f32), String> {
    let mut reader = hound::WavReader::open(path).map_err(|e| e.to_string())?;
    let spec = reader.spec();
    let channels = spec.channels.max(1) as usize;
    let frames = reader.duration() as usize;
    let duration = frames as f32 / spec.sample_rate as f32;
    let per_bucket = frames.div_ceil(BUCKETS).max(1);

    let samples: Box<dyn Iterator<Item = f32>> = match spec.sample_format {
        hound::SampleFormat::Float => Box::new(reader.samples::<f32>().map(|s| s.unwrap_or(0.0))),
        hound::SampleFormat::Int => {
            let scale = 1.0 / (1_i64 << (spec.bits_per_sample - 1)) as f32;
            Box::new(
                reader
                    .samples::<i32>()
                    .map(move |s| s.unwrap_or(0) as f32 * scale),
            )
        }
    };

    let mut peaks = Vec::with_capacity(BUCKETS);
    let (mut lo, mut hi) = (0.0_f32, 0.0_f32);
    let mut acc = 0.0_f32;
    let mut ch = 0;
    let mut in_bucket = 0;
    for s in samples {
        acc += s;
        ch += 1;
        if ch == channels {
            let v = acc / channels as f32;
            lo = lo.min(v);
            hi = hi.max(v);
            acc = 0.0;
            ch = 0;
            in_bucket += 1;
            if in_bucket == per_bucket {
                peaks.push((lo, hi));
                lo = 0.0;
                hi = 0.0;
                in_bucket = 0;
            }
        }
    }
    if in_bucket > 0 {
        peaks.push((lo, hi));
    }
    Ok((peaks, duration))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peaks_of_square_wave() {
        let path = std::env::temp_dir().join("music_shredder_peaks.wav");
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: 8000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut w = hound::WavWriter::create(&path, spec).expect("create");
        for i in 0..16000 {
            let v = if i % 2 == 0 { 0.5 } else { -0.5 };
            w.write_sample(v).expect("w");
            w.write_sample(v).expect("w");
        }
        w.finalize().expect("fin");
        let (peaks, dur) = wav_peaks(&path).expect("peaks");
        assert!((dur - 2.0).abs() < 1e-3);
        assert!(!peaks.is_empty() && peaks.len() <= BUCKETS + 1);
        assert!((peaks[0].1 - 0.5).abs() < 1e-6 && (peaks[0].0 + 0.5).abs() < 1e-6);
        let _ = std::fs::remove_file(path);
    }
}
