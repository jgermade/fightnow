//! Music that a mod brings, instead of some of that of the board.

use super::{SAMPLE_RATE, orders};
use alloc::{sync::Arc, vec::Vec};

/// How loud a track is, if the mod does not say it, in 1/100. The music of the board is not as loud as
/// what is usual in a file.
pub(crate) const USUAL_VOLUME: u32 = 50;
/// How loud a track is while it does not fade.
const FULL: u32 = 1 << 16;
/// How fast the music fades, like that of the board: each frame it loses a part of what is left, which
/// is the speed that is asked for divided by this.
const FADE: u32 = 7200;

/// Whether an order is for music, which takes the place of the one that is playing. The others play
/// over it.
pub(crate) const fn is_music(order: u8) -> bool {
    matches!(order, 0x01..=0x13 | 0x16 | 0x18..=0x1F)
}

/// Some recorded music.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    /// One channel.
    pub samples: Vec<i16>,
    /// Samples per second.
    pub rate: u32,
    /// Where it goes on after its end, in samples. If not, it plays once.
    pub again: Option<usize>,
    /// How loud, in 1/100.
    pub volume: u32,
}

impl Track {
    /// Reads a WAV file with 16-bit samples. With two channels, it takes both together.
    pub(crate) fn read_wav(data: &[u8]) -> Result<Self, &'static str> {
        const DAMAGED: &str = "the sound is damaged";
        let mut rest = data
            .strip_prefix(b"RIFF")
            .and_then(|rest| rest.get(4..))
            .and_then(|rest| rest.strip_prefix(b"WAVE"))
            .ok_or("it is not a WAV file")?;
        let mut format = None;
        while let Some((kind, after)) = rest.split_first_chunk::<4>() {
            let (length, after) = after.split_first_chunk().ok_or(DAMAGED)?;
            let length = u32::from_le_bytes(*length) as usize;
            // Some programs do not come back to write the length.
            let contents = &after[..length.min(after.len())];
            match kind {
                b"fmt " => {
                    let format_: [u8; 16] = *contents.first_chunk().ok_or(DAMAGED)?;
                    let half = |at| u16::from_le_bytes([format_[at], format_[at + 1]]);
                    let [_, _, _, _, a, b, c, d, ..] = format_;
                    let rate = u32::from_le_bytes([a, b, c, d]);
                    if !matches!(half(0), 1 | 0xFFFE) || half(14) != 16 {
                        return Err("the sound has to be saved with samples of 16 bits (PCM)");
                    }
                    if !matches!(half(2), 1 | 2) || !(8_000..=192_000).contains(&rate) {
                        return Err("the sound has to have one channel or two");
                    }
                    format = Some((rate, usize::from(half(2))));
                }
                b"data" => {
                    let (rate, channels) = format.ok_or(DAMAGED)?;
                    let sample = |bytes: &[u8]| i32::from(i16::from_le_bytes([bytes[0], bytes[1]]));
                    let samples: Vec<_> = contents
                        .chunks_exact(2 * channels)
                        .map(|all| {
                            (all.chunks_exact(2).map(sample).sum::<i32>() / channels as i32) as i16
                        })
                        .collect();
                    if samples.is_empty() {
                        return Err("there is no sound in it");
                    }
                    return Ok(Self { samples, rate, again: Some(0), volume: USUAL_VOLUME });
                }
                _ => {}
            }
            rest = after.get(length.saturating_add(length % 2)..).unwrap_or_default();
        }
        Err(DAMAGED)
    }
}

/// What plays the tracks.
#[derive(Debug, Clone, Default)]
pub(super) struct Player {
    /// They take the place of these orders.
    tracks: Vec<(u8, Arc<Track>)>,
    playing: Option<Playing>,
}

#[derive(Debug, Clone)]
struct Playing {
    track: Arc<Track>,
    at: usize,
    /// Part of the next sample, of [`SAMPLE_RATE`].
    part: u32,
    volume: u32,
    fade: u8,
}

impl Player {
    pub fn new(tracks: Vec<(u8, Arc<Track>)>) -> Self {
        Self { tracks, playing: None }
    }

    /// Follows an order of the game, and returns the one that the board has to follow.
    pub fn follow(&mut self, order: u8, fade: u8) -> u8 {
        if let Some((_, track)) = self.tracks.iter().find(|(place, _)| *place == order) {
            let track = track.clone();
            self.playing = Some(Playing { track, at: 0, part: 0, volume: FULL, fade: 0 });
            return orders::NO_MUSIC as u8;
        }
        if is_music(order) || orders::SILENCE.contains(&order.into()) {
            self.playing = None;
        } else if order == orders::FADE as u8
            && let Some(playing) = &mut self.playing
        {
            playing.fade = fade;
        }
        order
    }

    /// Goes on for a frame of the game.
    pub fn frame(&mut self) {
        if let Some(playing) = &mut self.playing {
            playing.volume -= playing.volume * u32::from(playing.fade) / FADE;
        }
    }

    /// The next sample, of [`SAMPLE_RATE`] per second.
    pub fn sample(&mut self) -> i32 {
        let Some(playing) = &mut self.playing else { return 0 };
        let Track { samples, rate, again, volume } = &*playing.track;
        let after = if playing.at + 1 < samples.len() { Some(playing.at + 1) } else { *again };
        let [now, next] = [Some(playing.at), after]
            .map(|at| at.and_then(|at| samples.get(at)).map_or(0, |sample| i64::from(*sample)));
        let between = now + (next - now) * i64::from(playing.part) / i64::from(SAMPLE_RATE);
        let loud = between * i64::from(*volume) / 100 * i64::from(playing.volume) / i64::from(FULL);
        playing.part += rate;
        while playing.part >= SAMPLE_RATE {
            playing.part -= SAMPLE_RATE;
            playing.at += 1;
            if playing.at >= samples.len() {
                let Some(start) = again else {
                    self.playing = None;
                    break;
                };
                playing.at = *start;
            }
        }
        loud as i32
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use alloc::vec;

    pub(crate) fn wav(channels: u16, bits: u16, rate: u32, samples: &[i16]) -> Vec<u8> {
        let mut file = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0".to_vec();
        file.extend(channels.to_le_bytes());
        file.extend(rate.to_le_bytes());
        file.extend([0; 6]);
        file.extend(bits.to_le_bytes());
        // Something else, with an odd length.
        file.extend(b"LIST\x03\0\0\0abc\0data");
        file.extend((2 * samples.len() as u32).to_le_bytes());
        file.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
        file
    }

    #[test]
    fn reads_sound_files() {
        let track = Track::read_wav(&wav(1, 16, 22_050, &[1, -2])).unwrap();
        assert_eq!((track.samples, track.rate, track.again), (vec![1, -2], 22_050, Some(0)));
        let track = Track::read_wav(&wav(2, 16, 44_100, &[100, 300, 32767, 32767])).unwrap();
        assert_eq!(track.samples, [200, 32767]);
        let error = |file: &[u8]| Track::read_wav(file).unwrap_err();
        assert!(error(&wav(1, 24, 44_100, &[1])).contains("16 bits"));
        assert!(error(&wav(6, 16, 44_100, &[1])).contains("one channel"));
        assert!(error(&wav(1, 16, 44_100, &[])).contains("no sound"));
        assert!(error(b"OggS").contains("WAV"));
        let file = wav(1, 16, 44_100, &[1]);
        for length in 0..file.len() - 1 {
            assert!(Track::read_wav(&file[..length]).is_err(), "{length}");
        }
    }

    fn player(again: Option<usize>, rate: u32) -> Player {
        let samples = vec![100, 200, 300];
        Player::new(vec![(1, Arc::new(Track { samples, rate, again, volume: 100 }))])
    }

    fn play(player: &mut Player, samples: usize) -> Vec<i32> {
        (0..samples).map(|_| player.sample()).collect()
    }

    #[test]
    fn a_track_goes_on_from_its_place_or_ends() {
        let mut one = player(Some(1), SAMPLE_RATE);
        assert_eq!(play(&mut one, 1), [0]);
        assert_eq!(one.follow(1, 0), 0xF7);
        assert_eq!(play(&mut one, 6), [100, 200, 300, 200, 300, 200]);
        let mut one = player(None, SAMPLE_RATE / 2);
        one.follow(1, 0);
        assert_eq!(play(&mut one, 8), [100, 150, 200, 250, 300, 150, 0, 0]);
    }

    #[test]
    fn other_music_or_silence_ends_it_and_an_effect_does_not() {
        for (order, goes_on) in
            [(2, false), (0xF0, false), (0xF7, false), (0x25, true), (0xFF, true)]
        {
            let mut one = player(Some(0), SAMPLE_RATE);
            one.follow(1, 0);
            assert_eq!(one.follow(order, 0), order);
            assert_eq!(play(&mut one, 1), [if goes_on { 100 } else { 0 }], "{order:x}");
        }
    }

    #[test]
    fn it_fades_as_fast_as_the_board() {
        let mut one = player(Some(0), SAMPLE_RATE * 3);
        one.follow(1, 0);
        one.follow(0xF9, 0x30);
        (0..150).for_each(|_| one.frame());
        assert_eq!(play(&mut one, 1), [36]);
        (0..1500).for_each(|_| one.frame());
        assert_eq!(play(&mut one, 1), [0]);
        // Another one starts as loud as always.
        one.follow(1, 0);
        one.frame();
        assert_eq!(play(&mut one, 1), [100]);
    }
}
