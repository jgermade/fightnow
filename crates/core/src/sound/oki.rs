//! The OKI MSM6295, which plays recorded sounds: voices and hits. It has four voices.
//!
//! The recordings are compressed: each sample is a change of 4 bits over the last one, whose
//! size depends on the changes before it (ADPCM).

/// Samples of a step of 16 changes grow by 1.1 each.
const STEPS: [i32; 49] = [
    16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130,
    143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796,
    876, 963, 1060, 1166, 1282, 1411, 1552,
];
/// Where the next step is, by the size of the change.
const STEP_CHANGES: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];
/// Volumes in 1/32, 3 dB apart. The other seven are silent.
const VOLUMES: [i32; 16] = [32, 22, 16, 11, 8, 6, 4, 3, 2, 0, 0, 0, 0, 0, 0, 0];

#[derive(Debug, Clone, Default)]
struct Voice {
    /// Next sample, in halves of a byte.
    next: u32,
    left: u32,
    volume: i32,
    level: i32,
    step: i32,
}

impl Voice {
    fn sample(&mut self, samples: &[u8]) -> i32 {
        if self.left == 0 {
            return 0;
        }
        let byte = samples.get(self.next as usize / 2).copied().unwrap_or(0);
        let change = i32::from(if self.next & 1 == 0 { byte >> 4 } else { byte & 0xF });
        self.next += 1;
        self.left -= 1;
        let step = STEPS[self.step as usize];
        let size = step / 8
            + (change & 1) * (step / 4)
            + (change >> 1 & 1) * (step / 2)
            + (change >> 2 & 1) * step;
        self.level += if change & 8 == 0 { size } else { -size };
        self.level = self.level.clamp(-2048, 2047);
        self.step = (self.step + STEP_CHANGES[change as usize & 7]).clamp(0, 48);
        self.level * self.volume / 2
    }
}

/// The chip.
#[derive(Debug, Clone, Default)]
pub struct Oki {
    voices: [Voice; 4],
    /// Recording that the next byte will start.
    chosen: Option<u8>,
}

impl Oki {
    /// Which voices are playing, in the lowest bits.
    pub fn status(&self) -> u8 {
        let playing = self.voices.iter().enumerate();
        playing.fold(0xF0, |status, (i, voice)| status | u8::from(voice.left > 0) << i)
    }

    /// A byte of an order: either two, to start a recording in some voices, or one to stop them.
    pub fn write(&mut self, samples: &[u8], value: u8) {
        if let Some(chosen) = self.chosen.take() {
            // The list of recordings: the first byte and the last one of each, with 18 bits.
            let address = |at: usize| {
                let at = usize::from(chosen) * 8 + at;
                let bytes = samples.get(at..at + 3).unwrap_or(&[0; 3]);
                bytes.iter().fold(0, |all, &byte| all << 8 | u32::from(byte)) & 0x3_FFFF
            };
            let (first, last) = (address(0), address(3));
            for (i, voice) in self.voices.iter_mut().enumerate() {
                // A voice that is playing goes on.
                if value & 0x10 << i != 0 && voice.left == 0 && first < last {
                    *voice = Voice {
                        next: 2 * first,
                        left: 2 * (last - first + 1),
                        volume: VOLUMES[usize::from(value & 0xF)],
                        level: -2,
                        step: 0,
                    };
                }
            }
        } else if value & 0x80 != 0 {
            self.chosen = Some(value & 0x7F);
        } else {
            for (i, voice) in self.voices.iter_mut().enumerate() {
                if value & 8 << i != 0 {
                    voice.left = 0;
                }
            }
        }
    }

    /// The next sample. Each voice has 16 bits.
    pub fn sample(&mut self, samples: &[u8]) -> i32 {
        self.voices.iter_mut().map(|voice| voice.sample(samples)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{vec, vec::Vec};

    /// The recording 1 has two bytes: the greatest changes up, and then down.
    fn recordings() -> Vec<u8> {
        let mut samples = vec![0; 0x102];
        samples[8..14].copy_from_slice(&[0, 1, 0, 0, 1, 1]);
        samples[0x100..].copy_from_slice(&[0x77, 0xFF]);
        samples
    }

    #[test]
    fn a_recording_plays_to_its_end() {
        let (samples, mut oki) = (recordings(), Oki::default());
        oki.write(&samples, 0x81);
        assert_eq!(oki.status(), 0xF0);
        oki.write(&samples, 0x20);
        assert_eq!(oki.status(), 0xF2);
        let played: Vec<_> = (0..5).map(|_| oki.sample(&samples)).collect();
        // The steps grow: 16, 34, 73 and 157, each one with its half, its quarter and its eighth.
        assert_eq!(played, [28 * 16, 91 * 16, -45 * 16, -338 * 16, 0]);
        assert_eq!(oki.status(), 0xF0);
    }

    #[test]
    fn a_voice_plays_quieter_and_stops() {
        let (samples, mut oki) = (recordings(), Oki::default());
        oki.write(&samples, 0x81);
        oki.write(&samples, 0x12);
        assert_eq!(oki.sample(&samples), 28 * 8);
        oki.write(&samples, 0x08);
        assert_eq!((oki.status(), oki.sample(&samples)), (0xF0, 0));
    }
}
