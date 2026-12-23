// BSD 3-Clause License
//
// Copyright (c) 2021, Aaron Giles
// All rights reserved.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are met:
//
// 1. Redistributions of source code must retain the above copyright notice, this
//    list of conditions and the following disclaimer.
//
// 2. Redistributions in binary form must reproduce the above copyright notice,
//    this list of conditions and the following disclaimer in the documentation
//    and/or other materials provided with the distribution.
//
// 3. Neither the name of the copyright holder nor the names of its
//    contributors may be used to endorse or promote products derived from
//    this software without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
// AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
// IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
// DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
// FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
// DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
// SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
// CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
// OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
// OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

//! The YM2151, which makes the music and some hits. It has eight voices, and each one joins
//! four sine waves that change the phase of each other (FM).
//!
//! It is a translation to Rust of the part of [ymfm](https://github.com/aaronsgiles/ymfm)
//! (commit 7c14828) that this chip needs, and gives the same samples. Its license is above.

mod tables;

use tables::{DETUNE, INCREMENTS, PHASE_STEPS, POWER, SINE};

/// Clocks of a sample.
pub const SAMPLE_CLOCKS: u32 = 64;
/// Clocks that the chip needs after a write.
const BUSY_CLOCKS: u32 = 64;
const MODE: usize = 0x14;
const TIMER_A: u8 = 1;
const TIMER_B: u8 = 2;
const BUSY: u8 = 0x80;

/// The highest attenuation, and the one from which nothing is heard.
const SILENT: u32 = 0x3FF;
const QUIET: u32 = 0x380;
/// Rates of attack from here on have no attack.
const NO_ATTACK: u32 = 62;
/// Every so many samples, the chip looks for voices that have ended.
const CHECK_SAMPLES: u32 = 4096;

/// What a voice does with its four waves: which ones change the phase of the second, third and
/// fourth ones, and if the first three are heard. The fourth one always is.
/// The numbers are places in the array of [`Ym2151::output`].
const ALGORITHMS: [([usize; 3], [bool; 3]); 8] = [
    ([1, 2, 3], [false, false, false]),
    ([0, 5, 3], [false, false, false]),
    ([0, 2, 6], [false, false, false]),
    ([1, 0, 7], [false, false, false]),
    ([1, 0, 3], [false, true, false]),
    ([1, 1, 1], [false, true, true]),
    ([1, 0, 0], [false, true, true]),
    ([0, 0, 0], [true, true, true]),
];

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Phase {
    Attack,
    Decay,
    Sustain,
    #[default]
    Release,
}

/// What the registers say about a wave.
#[derive(Debug, Clone, Copy, Default)]
struct Settings {
    /// Unless the LFO changes it all the time.
    step: Option<u32>,
    note: u32,
    detune: u32,
    /// Difference with the note, in 1/64 of a semitone.
    detune2: i32,
    /// In halves.
    multiple: u32,
    level: u32,
    sustain: u32,
    /// By [`Phase`].
    rates: [u32; 4],
    /// The LFO changes the volume too.
    tremolo: bool,
}

/// One of the 32 sine waves, with its envelope.
#[derive(Debug, Clone)]
struct Wave {
    phase: u32,
    attenuation: u32,
    envelope: Phase,
    key: bool,
    /// From the last write or, only for a sample, from the timer A.
    pressed: bool,
    pressed_by_timer: bool,
    settings: Settings,
}

impl Default for Wave {
    fn default() -> Self {
        Self {
            phase: 0,
            attenuation: SILENT,
            envelope: Phase::Release,
            key: false,
            pressed: false,
            pressed_by_timer: false,
            settings: Settings::default(),
        }
    }
}

#[derive(Debug, Clone, Default)]
struct Voice {
    feedback: [i32; 2],
    /// What the first wave gave in the last sample.
    last: i32,
    active: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct Timer {
    running: bool,
    /// Clocks until it ends.
    left: u32,
}

/// The chip.
#[derive(Debug, Clone)]
pub struct Ym2151 {
    registers: [u8; 256],
    address: u8,
    /// How much the LFO changes the frequency. It shares a register with the volume.
    vibrato: i32,
    status: u8,
    busy: u32,
    timers: [Timer; 2],
    clocks: u32,
    samples: u32,
    changed: bool,
    since_check: u32,
    envelope_counter: u32,
    lfo: u32,
    /// The LFO as a volume, with its depth.
    tremolo: u32,
    lfo_noise: [u8; 256],
    noise: u32,
    noise_counter: u32,
    noise_on: bool,
    waves: [Wave; 32],
    voices: [Voice; 8],
}

impl Default for Ym2151 {
    fn default() -> Self {
        let mut registers = [0; 256];
        registers[0x20..0x28].fill(0xC0);
        Self {
            registers,
            address: 0,
            vibrato: 0,
            status: 0,
            busy: 0,
            timers: [Timer::default(); 2],
            clocks: 0,
            samples: 0,
            changed: true,
            since_check: 0,
            envelope_counter: 0,
            lfo: 0,
            tremolo: 0,
            lfo_noise: [0; 256],
            noise: 1,
            noise_counter: 0,
            noise_on: false,
            waves: core::array::from_fn(|_| Wave::default()),
            voices: core::array::from_fn(|_| Voice::default()),
        }
    }
}

const fn bits(value: u32, first: u32, count: u32) -> u32 {
    value >> first & ((1 << count) - 1)
}

impl Ym2151 {
    /// Which timers have ended, in the two lowest bits, and if it is still busy.
    pub fn status(&self) -> u8 {
        self.status | if self.busy > 0 { BUSY } else { 0 }
    }

    /// If it asks the processor for attention.
    pub fn interrupts(&self) -> bool {
        self.status != 0
    }

    /// Chooses the register that [`write`](Self::write) will change.
    pub fn choose(&mut self, register: u8) {
        self.address = register;
    }

    /// Changes the register that was chosen.
    pub fn write(&mut self, value: u8) {
        self.busy = BUSY_CLOCKS;
        self.changed = true;
        let register = usize::from(self.address);
        match register {
            0x19 if value & 0x80 != 0 => self.vibrato = i32::from(value & 0x7F),
            0x1A => {}
            _ => self.registers[register] = value,
        }
        if register == 8 {
            for i in 0..4 {
                self.waves[wave_of(usize::from(value & 7), i)].pressed = value >> (3 + i) & 1 != 0;
            }
        } else if register == MODE {
            self.status &= !(value >> 4 & 3);
            // The clock of the timer B never stops, so its first turn is shorter.
            self.load(1, value & 2 != 0, self.samples & 15);
            self.load(0, value & 1 != 0, 0);
        }
    }

    fn load(&mut self, number: usize, runs: bool, early: u32) {
        let timer = &mut self.timers[number];
        if runs && !timer.running {
            let register = |at: usize| u32::from(self.registers[at]);
            let samples = if number == 0 {
                1024 - (register(0x10) << 2 | register(0x11) & 3)
            } else {
                16 * (256 - register(0x12))
            };
            timer.left = (samples - early) * SAMPLE_CLOCKS;
        }
        timer.running = runs;
    }

    /// Lets time go on, up to [`SAMPLE_CLOCKS`], and returns a sample (left and right) if there
    /// is a new one.
    pub fn advance(&mut self, clocks: u32) -> Option<[i32; 2]> {
        self.busy = self.busy.saturating_sub(clocks);
        for number in 0..2 {
            let Timer { running, left } = self.timers[number];
            if !running || left > clocks {
                self.timers[number].left = left.saturating_sub(clocks);
                continue;
            }
            self.timers[number].running = false;
            self.load(number, true, 0);
            self.timers[number].left -= clocks - left;
            let mode = self.registers[MODE];
            if mode & 4 << number != 0 {
                self.status |= [TIMER_A, TIMER_B][number];
            }
            if number == 0 && mode & 0x80 != 0 {
                self.waves.iter_mut().for_each(|wave| wave.pressed_by_timer = true);
                self.changed = true;
            }
        }
        self.clocks += clocks;
        if self.clocks < SAMPLE_CLOCKS {
            return None;
        }
        self.clocks -= SAMPLE_CLOCKS;
        Some(self.sample())
    }

    fn sample(&mut self) -> [i32; 2] {
        self.samples = self.samples.wrapping_add(1);
        let checks = self.since_check >= CHECK_SAMPLES;
        if self.changed || checks {
            (self.changed, self.since_check) = (false, 0);
            for number in 0..8 {
                self.prepare(number);
            }
        } else {
            self.since_check += 1;
        }
        // Envelopes move once every three samples.
        self.envelope_counter += 1;
        let moves = self.envelope_counter & 3 == 3;
        if moves {
            self.envelope_counter += 1;
        }
        let vibrato = self.advance_lfo();
        for voice in 0..8 {
            let Voice { feedback, last, .. } = &mut self.voices[voice];
            *feedback = [feedback[1], *last];
            let sensitivity = u32::from(self.registers[0x38 + voice]) >> 4 & 7;
            for i in 0..4 {
                let wave = &mut self.waves[wave_of(voice, i)];
                if moves {
                    wave.move_envelope(self.envelope_counter >> 2);
                }
                let settings = &wave.settings;
                let step = settings.step.unwrap_or_else(|| settings.step(sensitivity, vibrato));
                wave.phase = wave.phase.wrapping_add(step);
            }
        }
        let mut sum = [0; 2];
        for voice in 0..8 {
            if !self.voices[voice].active {
                continue;
            }
            let value = self.output(voice);
            let sides = self.registers[0x20 + voice];
            sum[0] += if sides & 0x40 != 0 { value } else { 0 };
            sum[1] += if sides & 0x80 != 0 { value } else { 0 };
        }
        sum.map(through_converter)
    }

    /// Reads the registers of a voice after a change.
    fn prepare(&mut self, voice: usize) {
        let register = |at: usize| u32::from(self.registers[at]);
        let note = bits(register(0x28 + voice), 0, 7) << 6 | register(0x30 + voice) >> 2;
        let sensitivity = bits(register(0x38 + voice), 4, 3);
        let key_code = bits(note, 8, 5);
        let mut active = false;
        for i in 0..4 {
            let number = wave_of(voice, i);
            let register = |at: usize| u32::from(self.registers[at + number]);
            let faster = key_code >> (3 - bits(register(0x80), 6, 2));
            let rate = |rate: u32| if rate == 0 { 0 } else { (rate + faster).min(63) };
            let sustain = register(0xE0) >> 4;
            let mut settings = Settings {
                step: None,
                note,
                detune: bits(register(0x40), 4, 3),
                detune2: [0, 384, 500, 608][bits(register(0xC0), 6, 2) as usize],
                multiple: (2 * bits(register(0x40), 0, 4)).max(1),
                level: bits(register(0x60), 0, 7) << 3,
                sustain: (sustain | (sustain + 1) & 0x10) << 5,
                rates: [
                    rate(2 * bits(register(0x80), 0, 5)),
                    rate(2 * bits(register(0xA0), 0, 5)),
                    rate(2 * bits(register(0xC0), 0, 5)),
                    rate(4 * bits(register(0xE0), 0, 4) + 2),
                ],
                tremolo: register(0xA0) & 0x80 != 0,
            };
            if self.vibrato == 0 || sensitivity == 0 {
                settings.step = Some(settings.step(sensitivity, 0));
            }
            let wave = &mut self.waves[number];
            wave.settings = settings;
            wave.press();
            active |= wave.envelope != Phase::Release || wave.attenuation < QUIET;
        }
        self.voices[voice].active = active;
    }

    /// Moves the slow wave that changes the others, and the noise. Returns how much it changes
    /// the frequency now.
    fn advance_lfo(&mut self) -> i32 {
        let register = |at: usize| u32::from(self.registers[at]);
        for _ in 0..2 {
            self.noise <<= 1;
            self.noise |= bits(self.noise, 17, 1) ^ bits(self.noise, 14, 1) ^ 1;
            self.noise_counter += 1;
            if self.noise_counter > bits(register(0x0F), 0, 5) ^ 0x1F {
                self.noise_counter = 0;
                self.noise_on = bits(self.noise, 17, 1) != 0;
            }
        }
        let rate = register(0x18);
        self.lfo = self.lfo.wrapping_add((0x10 | rate & 0xF) << (rate >> 4));
        if register(1) & 2 != 0 {
            self.lfo = 0;
        }
        let now = bits(self.lfo, 22, 8) as u8;
        self.lfo_noise[usize::from(now.wrapping_add(1))] = bits(self.noise, 17, 8) as u8;
        // As a volume, and as a frequency.
        let (volume, frequency) = match register(0x1B) & 3 {
            0 => (!now, now),
            1 => {
                let high = if now & 0x80 == 0 { 0xFF } else { 0 };
                (high, high ^ 0x80)
            }
            2 => {
                let high = if now & 0x80 == 0 { !now << 1 } else { now << 1 };
                (high, if now & 0x40 == 0 { !high } else { high })
            }
            _ => [self.lfo_noise[usize::from(now)]; 2].into(),
        };
        self.tremolo = (u32::from(volume) * bits(register(0x19), 0, 7)) >> 7;
        (i32::from(frequency as i8) * self.vibrato) >> 7
    }

    /// Joins the four waves of a voice.
    fn output(&mut self, voice: usize) -> i32 {
        let settings = self.registers[0x20 + voice];
        let sensitivity = self.registers[0x38 + voice] & 3;
        let tremolo = if sensitivity == 0 { 0 } else { self.tremolo << (sensitivity - 1) };
        let waves = [0, 1, 2, 3].map(|i| &self.waves[wave_of(voice, i)]);

        let Voice { feedback: [before, last], .. } = self.voices[voice];
        let feedback = settings >> 3 & 7;
        let change = if feedback == 0 { 0 } else { (before + last) >> (10 - feedback) };
        let first = waves[0].value(change, tremolo);
        self.voices[voice].last = first;

        let (inputs, heard) = ALGORITHMS[usize::from(settings & 7)];
        // Nothing, each of the first three waves, nothing again, and their sums.
        let mut outputs = [0, first, 0, 0, 0, 0, 0, 0];
        outputs[2] = waves[1].value(outputs[inputs[0]] >> 1, tremolo);
        outputs[5] = first + outputs[2];
        outputs[3] = waves[2].value(outputs[inputs[1]] >> 1, tremolo);
        outputs[6] = first + outputs[3];
        outputs[7] = outputs[2] + outputs[3];
        let mut result = if voice == 7 && self.registers[0x0F] & 0x80 != 0 {
            let volume = ((waves[3].attenuation(tremolo) ^ 0x3FF) << 1) as i32;
            if self.noise_on { -volume } else { volume }
        } else {
            waves[3].value(outputs[inputs[2]] >> 1, tremolo)
        };
        for (i, heard) in heard.into_iter().enumerate() {
            if heard {
                result = (result + outputs[i + 1]).clamp(-32768, 32767);
            }
        }
        result
    }
}

/// Number of a wave of a voice, in the order in which they are joined.
const fn wave_of(voice: usize, i: usize) -> usize {
    voice + [0, 16, 8, 24][i]
}

/// The external converter has 10 bits, and an exponent of 3.
fn through_converter(value: i32) -> i32 {
    let value = value.clamp(-32768, 32767);
    let size = (value ^ value >> 31) as u32;
    let lost = (32 - size.leading_zeros()).saturating_sub(9);
    value >> lost << lost
}

impl Settings {
    /// How much the phase moves in a sample.
    fn step(&self, sensitivity: u32, vibrato: i32) -> u32 {
        let mut change = self.detune2;
        if sensitivity > 5 {
            change += vibrato << (sensitivity - 5);
        } else if sensitivity > 0 {
            change += vibrato >> (6 - sensitivity);
        }
        let detune = i32::from(DETUNE[bits(self.note, 8, 5) as usize][self.detune as usize & 3]);
        let detune = if self.detune & 4 == 0 { detune } else { -detune };
        (note_step(self.note, change).wrapping_add_signed(detune)).wrapping_mul(self.multiple) >> 1
    }
}

/// How much the phase moves with a note: octave (3 bits), semitone (4 bits, but one of every
/// four is not used), and 1/64 of a semitone.
fn note_step(note: u32, change: i32) -> u32 {
    let semitone = bits(note, 6, 4) - bits(note, 8, 2);
    let octave = bits(note, 10, 3) as i32;
    let place = (semitone << 6 | bits(note, 0, 6)) as i32 + change;
    let octave = octave + place.div_euclid(768);
    match octave {
        ..0 => PHASE_STEPS[0] >> 7,
        0..8 => PHASE_STEPS[place.rem_euclid(768) as usize] >> (7 - octave),
        _ => PHASE_STEPS[767],
    }
}

impl Wave {
    /// Follows its key.
    fn press(&mut self) {
        let pressed = self.pressed | core::mem::take(&mut self.pressed_by_timer);
        if pressed == self.key {
            return;
        }
        self.key = pressed;
        if !pressed {
            self.envelope = Phase::Release;
        } else if self.envelope != Phase::Attack {
            self.envelope = Phase::Attack;
            self.phase = 0;
            if self.settings.rates[Phase::Attack as usize] >= NO_ATTACK {
                self.attenuation = 0;
            }
        }
    }

    fn move_envelope(&mut self, counter: u32) {
        if self.envelope == Phase::Attack && self.attenuation == 0 {
            self.envelope = Phase::Decay;
        }
        if self.envelope == Phase::Decay && self.attenuation >= self.settings.sustain {
            self.envelope = Phase::Sustain;
        }
        let rate = self.settings.rates[self.envelope as usize];
        let shift = rate >> 2;
        let counter = counter << shift;
        if bits(counter, 0, 11) != 0 {
            return;
        }
        let digit = bits(counter, shift.max(11), 3);
        let increment = bits(INCREMENTS[rate as usize], 4 * digit, 4);
        if self.envelope != Phase::Attack {
            self.attenuation = (self.attenuation + increment).min(SILENT);
        } else if rate < NO_ATTACK {
            // In 16 bits, as if it were negative.
            let change = (!(self.attenuation as i32) * increment as i32) >> 4;
            self.attenuation = self.attenuation.wrapping_add_signed(change);
        }
    }

    fn attenuation(&self, tremolo: u32) -> u32 {
        let tremolo = if self.settings.tremolo { tremolo } else { 0 };
        (self.attenuation + tremolo + self.settings.level).min(SILENT)
    }

    /// Its value, with 14 bits, if something else moves its phase.
    fn value(&self, change: i32, tremolo: u32) -> i32 {
        if self.attenuation > QUIET {
            return 0;
        }
        let phase = (self.phase >> 10).wrapping_add_signed(change);
        let place = if phase & 0x100 == 0 { phase } else { !phase };
        let sine = u32::from(SINE[place as usize & 0xFF]);
        let attenuation = sine + (self.attenuation(tremolo) << 2);
        let volume = (u32::from(POWER[attenuation as usize & 0xFF]) | 0x400) << 2;
        let volume = (volume >> (attenuation >> 8)) as i32;
        if phase & 0x200 == 0 { volume } else { -volume }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    fn set(ym: &mut Ym2151, register: u8, value: u8) {
        ym.choose(register);
        ym.write(value);
    }

    fn samples(ym: &mut Ym2151, count: usize) -> Vec<[i32; 2]> {
        core::iter::from_fn(|| Some(ym.advance(SAMPLE_CLOCKS))).flatten().take(count).collect()
    }

    #[test]
    fn a_wave_has_its_note() {
        let mut ym = Ym2151::default();
        assert!(samples(&mut ym, 100).iter().all(|sample| *sample == [0, 0]));
        // Only the left side, four waves apart, and the last one alone with all its volume.
        set(&mut ym, 0x20, 0x47);
        set(&mut ym, 0x28, 0x4A);
        for wave in [0x00, 0x08, 0x10, 0x18] {
            set(&mut ym, 0x40 + wave, 1);
            set(&mut ym, 0x60 + wave, if wave == 0x18 { 0 } else { 127 });
            set(&mut ym, 0x80 + wave, 31);
            set(&mut ym, 0xE0 + wave, 0x0F);
        }
        set(&mut ym, 8, 0x78);
        let one_second = samples(&mut ym, 55_930);
        let left: Vec<_> = one_second.iter().map(|sample| sample[0]).collect();
        let rises = left.windows(2).filter(|pair| pair[0] < 0 && pair[1] >= 0).count();
        assert!((439..=441).contains(&rises), "{rises}");
        assert!((7000..=8200).contains(left.iter().max().unwrap()));
        assert!(one_second.iter().all(|sample| sample[1] == 0));

        // It ends soon after the key is up.
        set(&mut ym, 8, 0);
        assert!(samples(&mut ym, 2000)[1000..].iter().all(|sample| sample[0].abs() < 8));
    }

    #[test]
    fn a_timer_asks_for_attention() {
        let mut ym = Ym2151::default();
        // 1024 - 1020 samples.
        set(&mut ym, 0x10, 0xFF);
        set(&mut ym, 0x11, 0);
        set(&mut ym, 0x14, 0x05);
        assert_eq!(ym.status(), BUSY);
        samples(&mut ym, 3);
        assert!(!ym.interrupts());
        samples(&mut ym, 1);
        assert_eq!((ym.interrupts(), ym.status()), (true, 1));
        set(&mut ym, 0x14, 0x15);
        assert!(!ym.interrupts());
    }
}
