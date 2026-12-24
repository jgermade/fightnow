//! Plays the samples of the game.

use fightnow_core::sound::Format;
use sdl3::{
    AudioSubsystem,
    audio::{AudioFormat, AudioSpec, AudioStreamOwner},
};
use std::time::Duration;

/// Parts of a second that should wait to be played, and those that are a delay that is heard.
const WAITING: usize = 20;
const TOO_MANY: usize = 5;
/// How much faster or slower the game goes to keep to [`WAITING`]: 1/200.
const LARGEST_CHANGE: f64 = 0.005;

/// The sound output.
pub struct Speaker {
    stream: AudioStreamOwner,
    format: Format,
}

impl Speaker {
    pub fn new(audio: &AudioSubsystem, format: Format) -> Result<Self, String> {
        let spec = AudioSpec {
            freq: Some(format.rate as i32),
            channels: Some(format.channels as i32),
            format: Some(AudioFormat::s16_sys()),
        };
        let device = audio.default_playback_device();
        let stream = device.open_device_stream(Some(&spec)).map_err(|e| e.to_string())?;
        stream.resume().map_err(|e| e.to_string())?;
        Ok(Self { stream, format })
    }

    /// What it was made for.
    pub fn format(&self) -> Format {
        self.format
    }

    /// Samples in a second, for all the speakers.
    fn second(&self) -> usize {
        (self.format.rate * self.format.channels) as usize
    }

    fn waiting(&self) -> usize {
        // On an error there is nothing better to do than going at the normal speed.
        self.stream
            .queued_bytes()
            .map_or(self.second() / WAITING, |bytes| bytes.max(0) as usize / 2)
    }

    /// How long a frame should last now.
    pub fn pace(&self, frame: Duration) -> Duration {
        frame.mul_f64(pace(self.waiting() as f64 / (self.second() / WAITING) as f64))
    }

    /// Adds the samples of a frame. The volume goes from 0 to 100.
    pub fn play(&mut self, samples: &[i16], volume: u32) {
        let (waiting, wanted) = (self.waiting(), self.second() / WAITING);
        let wanted = wanted - wanted % self.format.channels as usize;
        let result = (|| {
            self.stream.set_gain(volume as f32 / 100.0)?;
            if waiting > self.second() / TOO_MANY {
                self.stream.clear()?;
            }
            if waiting == 0 {
                // It stopped: some silence first, so that it does not stop again at once.
                self.stream.put_data_i16(&vec![0; wanted - samples.len().min(wanted)])?;
            }
            self.stream.put_data_i16(samples)
        })();
        if let Err(error) = result {
            eprintln!("sound: {error}");
        }
    }
}

/// The more that waits, as a part of what should, the longer the frames.
fn pace(waiting: f64) -> f64 {
    1.0 + (waiting - 1.0).clamp(-1.0, 1.0) * LARGEST_CHANGE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_follows_the_sound() {
        assert_eq!(pace(1.0), 1.0);
        assert_eq!((pace(0.0), pace(10.0)), (0.995, 1.005));
    }
}
