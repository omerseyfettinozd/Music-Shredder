//! Sample-accurate multi-stem player with live mute / solo / gain.
//!
//! All stems are decoded in lockstep inside one rodio `Source` and summed per
//! sample, so they can never drift apart, and seeking moves them together.

use rodio::source::SeekError;
use rodio::{
    ChannelCount, Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, SampleRate, Source,
};
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

type StemDecoder = Decoder<BufReader<File>>;

pub struct StemMix {
    decoders: Vec<StemDecoder>,
    gains: Arc<Vec<AtomicU32>>,
    channels: ChannelCount,
    rate: SampleRate,
    duration: Option<Duration>,
}

impl Iterator for StemMix {
    type Item = rodio::Sample;

    fn next(&mut self) -> Option<Self::Item> {
        let mut any = false;
        let mut sum = 0.0;
        for (dec, gain) in self.decoders.iter_mut().zip(self.gains.iter()) {
            if let Some(s) = dec.next() {
                any = true;
                sum += s * f32::from_bits(gain.load(Ordering::Relaxed));
            }
        }
        any.then_some(sum.clamp(-1.0, 1.0))
    }
}

impl Source for StemMix {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        self.channels
    }
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        self.duration
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        for d in &mut self.decoders {
            d.try_seek(pos)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct ChannelState {
    pub volume: f32,
    pub mute: bool,
    pub solo: bool,
}

impl Default for ChannelState {
    fn default() -> Self {
        Self {
            volume: 1.0,
            mute: false,
            solo: false,
        }
    }
}

pub struct StemPlayer {
    _sink: MixerDeviceSink,
    player: Player,
    gains: Arc<Vec<AtomicU32>>,
    pub channels: Vec<ChannelState>,
    pub paths: Vec<PathBuf>,
    pub duration: f32,
}

impl StemPlayer {
    pub fn load(paths: Vec<PathBuf>, duration: f32) -> Result<Self, String> {
        let mut sink =
            DeviceSinkBuilder::open_default_sink().map_err(|e| format!("Audio output: {e}"))?;
        sink.log_on_drop(false);
        let player = Player::connect_new(sink.mixer());
        player.pause();
        let gains = Arc::new(
            paths
                .iter()
                .map(|_| AtomicU32::new(1.0_f32.to_bits()))
                .collect::<Vec<_>>(),
        );
        let mut me = Self {
            _sink: sink,
            player,
            gains,
            channels: vec![ChannelState::default(); paths.len()],
            paths,
            duration,
        };
        me.rebuild()?;
        Ok(me)
    }

    fn rebuild(&mut self) -> Result<(), String> {
        let mut decoders = Vec::new();
        for p in &self.paths {
            let f = File::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
            decoders.push(Decoder::try_from(f).map_err(|e| format!("{}: {e}", p.display()))?);
        }
        let first = decoders.first().ok_or("No stems to play")?;
        let mix = StemMix {
            channels: first.channels(),
            rate: first.sample_rate(),
            duration: first.total_duration(),
            decoders,
            gains: self.gains.clone(),
        };
        self.player.clear();
        self.player.append(mix);
        self.player.pause();
        Ok(())
    }

    /// Push mute/solo/volume state into the audio thread.
    pub fn apply_mix(&self) {
        let any_solo = self.channels.iter().any(|c| c.solo);
        for (c, g) in self.channels.iter().zip(self.gains.iter()) {
            let audible = if any_solo { c.solo } else { !c.mute };
            let v = if audible { c.volume } else { 0.0 };
            g.store(v.to_bits(), Ordering::Relaxed);
        }
    }

    pub fn is_playing(&self) -> bool {
        !self.player.is_paused() && !self.player.empty()
    }

    pub fn toggle(&mut self) {
        if self.player.empty() {
            let _ = self.rebuild();
        } else if self.player.is_paused() && self.position() >= self.duration - 0.05 {
            // Paused at the very end: play again from the start.
            self.seek(0.0);
        }
        if self.player.is_paused() {
            self.player.play();
        } else {
            self.player.pause();
        }
    }

    pub fn position(&self) -> f32 {
        if self.player.empty() {
            0.0
        } else {
            self.player.get_pos().as_secs_f32()
        }
    }

    pub fn seek(&mut self, seconds: f32) {
        if self.player.empty() {
            let _ = self.rebuild();
        }
        let target = Duration::from_secs_f32(seconds.clamp(0.0, self.duration.max(0.0)));
        if self.player.try_seek(target).is_err() {
            // Fallback for formats without seek support: restart from zero.
            let _ = self.rebuild();
        }
    }

    pub fn set_master(&self, v: f32) {
        self.player.set_volume(v);
    }
}
