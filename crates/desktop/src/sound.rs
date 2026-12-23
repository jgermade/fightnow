//! Plays the samples of the game.

use fightnow_core::sound::SAMPLE_RATE;
use sdl3::{
    AudioSubsystem,
    audio::{AudioFormat, AudioSpec, AudioStreamOwner},
};
use std::time::Duration;

/// Samples that should wait to be played, 50 ms, and those that are a delay that is heard.
const WAITING: usize = SAMPLE_RATE as usize / 20;
const TOO_MANY: usize = SAMPLE_RATE as usize / 5;
/// How much faster or slower the game goes to keep to [`WAITING`]: 1/200.
const LARGEST_CHANGE: f64 = 0.005;

/// The sound output.
pub struct Speaker {
    stream: AudioStreamOwner,
}

impl Speaker {
    pub fn new(audio: &AudioSubsystem) -> Result<Self, String> {
        let spec = AudioSpec {
            freq: Some(SAMPLE_RATE as i32),
            channels: Some(1),
            format: Some(AudioFormat::s16_sys()),
        };
        let device = audio.default_playback_device();
        let stream = device.open_device_stream(Some(&spec)).map_err(|e| e.to_string())?;
        stream.resume().map_err(|e| e.to_string())?;
        Ok(Self { stream })
    }

    fn waiting(&self) -> usize {
        // On an error there is nothing better to do than going at the normal speed.
        self.stream.queued_bytes().map_or(WAITING, |bytes| bytes.max(0) as usize / 2)
    }

    /// How long a frame should last now.
    pub fn pace(&self, frame: Duration) -> Duration {
        frame.mul_f64(pace(self.waiting()))
    }

    /// Adds the samples of a frame. The volume goes from 0 to 100.
    pub fn play(&mut self, samples: &[i16], volume: u32) {
        let waiting = self.waiting();
        let result = (|| {
            self.stream.set_gain(volume as f32 / 100.0)?;
            if waiting > TOO_MANY {
                self.stream.clear()?;
            }
            if waiting == 0 {
                // It stopped: some silence first, so that it does not stop again at once.
                self.stream.put_data_i16(&vec![0; WAITING - samples.len().min(WAITING)])?;
            }
            self.stream.put_data_i16(samples)
        })();
        if let Err(error) = result {
            eprintln!("sound: {error}");
        }
    }
}

/// The more that waits, the longer the frames.
fn pace(waiting: usize) -> f64 {
    let error = waiting as f64 / WAITING as f64 - 1.0;
    1.0 + error.clamp(-1.0, 1.0) * LARGEST_CHANGE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_follows_the_sound() {
        assert_eq!(pace(WAITING), 1.0);
        assert_eq!((pace(0), pace(10 * WAITING)), (0.995, 1.005));
    }
}
