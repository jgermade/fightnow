// license:BSD-3-Clause
// copyright-holders:Paul Leaman, Andreas Naive, Nicola Salmoria, Charles MacDonald

//! The encryption of the second board, for the ROM sets that bring its key.
//!
//! Only the code is encrypted, and the data that is read as a part of it. Two networks of four rounds take part:
//! the first one mixes the lower half of the address, counted in words, with the key, and what it gives
//! changes the key that the second one uses for the words that are there.
//!
//! Andreas Naive found how it works. This is a translation to Rust of the code by Nicola Salmoria in the emulator
//! [MAME](https://github.com/mamedev/mame), `src/mame/capcom/cps2crypt.cpp`. It belongs to the license in
//! `LICENSE-cps2crypt.txt`.

mod tables;

use alloc::{vec, vec::Vec};
use core::array;
use tables::{OF_ADDRESS, OF_WORD, SPREAD};

/// Bytes of the file with the key.
pub(super) const KEY_BYTES: usize = 20;
/// The words whose address has the same lower half have the same key.
const WORDS: usize = 0x1_0000;

/// It takes six bits, and gives two.
struct Substitution {
    /// What it gives, in digits.
    values: &'static [u8; 64],
    /// The bits that it takes. The others are only of the key...
    inputs: &'static [u8],
    /// ...and go with other bits of its part of the key.
    repeated: &'static [u8],
    outputs: [u8; 2],
}

struct Network {
    /// The bits of the number that go to each half.
    right: [u8; 8],
    left: [u8; 8],
    /// The bit of the key that each round takes, six for each substitution.
    key: [u8; 96],
    rounds: [[Substitution; 4]; 4],
}

/// A round, for each value of its half: the parts of the four substitutions, before the key.
type Inputs = [[u8; 256]; 4];
/// What each substitution gives, in its place.
type Outputs = [[u8; 64]; 4];

/// A network that is ready to be used many times.
struct Ready {
    network: Network,
    rounds: [(Inputs, Outputs); 4],
}

fn bit(value: u64, at: u8) -> u64 {
    value >> at & 1
}

/// Puts some bits of a number together, the first one in the lowest place.
fn gather(value: u64, bits: &[u8]) -> u64 {
    bits.iter().enumerate().fold(0, |all, (i, at)| all | bit(value, *at) << i)
}

/// The opposite of [`gather`].
fn scatter(value: u8, bits: &[u8; 8]) -> u16 {
    bits.iter().enumerate().fold(0, |all, (i, at)| all | u16::from(value >> i & 1) << at)
}

impl Ready {
    fn new(network: Network) -> Self {
        let rounds = network.rounds.each_ref().map(|round| {
            let inputs = round
                .each_ref()
                .map(|one| array::from_fn(|value| gather(value as u64, one.inputs) as u8));
            let outputs = round.each_ref().map(|one| {
                array::from_fn(|i| {
                    let value = one.values[i] - b'0';
                    (value & 1) << one.outputs[0] | (value >> 1) << one.outputs[1]
                })
            });
            (inputs, outputs)
        });
        Self { network, rounds }
    }

    /// The part of the key of each substitution of each round.
    fn keys(&self, key: u64) -> [[u8; 4]; 4] {
        array::from_fn(|round| {
            array::from_fn(|i| {
                let at = (round * 4 + i) * 6;
                let part = gather(key, &self.network.key[at..at + 6]) as u8;
                let one = &self.network.rounds[round][i];
                part ^ (gather(part.into(), one.repeated) as u8) << one.inputs.len()
            })
        })
    }

    fn mix(&self, value: u16, keys: &[[u8; 4]; 4]) -> u16 {
        let mut left = gather(value.into(), &self.network.left) as u8;
        let mut right = gather(value.into(), &self.network.right) as u8;
        for ((inputs, outputs), keys) in self.rounds.iter().zip(keys) {
            for i in 0..4 {
                left ^= outputs[i][usize::from(inputs[i][usize::from(right)] ^ keys[i])];
            }
            core::mem::swap(&mut left, &mut right);
        }
        // After an even number of rounds each half is in its place again, but goes to that of the other.
        scatter(left, &self.network.right) | scatter(right, &self.network.left)
    }
}

/// What the file with the key says: the key, and the first byte that is not encrypted.
fn read_key(file: &[u8; KEY_BYTES]) -> (u64, usize) {
    // Its bits are all in another order.
    let mut words = [0_u16; KEY_BYTES / 2];
    let bits = 8 * KEY_BYTES;
    for i in 0..bits {
        let at = (2 * bits - 3 - i) % bits;
        let value = u16::from(file[at / 8] >> (7 - at % 8) & 1);
        words[i / 16] |= value << (15 - i % 16);
    }
    // The lower half of the key comes last. What follows is for the board.
    let [a, b, c, d] = [words[0], words[1], words[2], words[3]].map(u64::from);
    let end = (usize::from(!words[9] & 0x3FF) + 1) << 14;
    (c << 48 | d << 32 | a << 16 | b, end)
}

/// Decrypts a program, that is big-endian.
pub(super) fn decrypt(program: &[u8], file: &[u8; KEY_BYTES]) -> Vec<u8> {
    let (key, end) = read_key(file);
    let (of_address, of_word) = (Ready::new(OF_ADDRESS), Ready::new(OF_WORD));
    let address_keys = of_address.keys(key);
    let mut code = vec![0; program.len()];
    code.copy_from_slice(program);
    let end = end.min(program.len());
    for at in 0..WORDS.min(end / 2) {
        let seed = of_address.mix(at as u16, &address_keys);
        let keys = of_word.keys(key ^ gather(seed.into(), &SPREAD));
        for word in (2 * at..end - 1).step_by(2 * WORDS) {
            let value = u16::from_be_bytes([program[word], program[word + 1]]);
            code[word..word + 2].copy_from_slice(&of_word.mix(value, &keys).to_be_bytes());
        }
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_word_has_its_own_key() {
        let program = [0x4E, 0x71].repeat(0x100);
        let code = decrypt(&program, &[0x5A; KEY_BYTES]);
        assert_eq!(code.len(), program.len());
        let (words, _) = code.as_chunks::<2>();
        let mut different = words.to_vec();
        different.sort_unstable();
        different.dedup();
        assert!(different.len() > 0xC0, "{}", different.len());
    }

    #[test]
    fn a_network_does_not_join_two_words() {
        let network = Ready::new(OF_WORD);
        let keys = network.keys(0x0123_4567_89AB_CDEF);
        let mut seen = vec![false; WORDS];
        (0..=u16::MAX).for_each(|word| seen[usize::from(network.mix(word, &keys))] = true);
        assert!(seen.into_iter().all(|one| one));
    }

    #[test]
    fn the_key_says_where_the_encryption_ends() {
        // All the bits are ones: the last word has a zero in the place of the sizes.
        assert_eq!(read_key(&[0xFF; KEY_BYTES]), (u64::MAX, 0x4000));
        assert_eq!(read_key(&[0; KEY_BYTES]), (0, 0x100_0000));
    }

    #[test]
    fn what_comes_after_the_end_is_not_encrypted() {
        let program = [0x12; 0x8000];
        let code = decrypt(&program, &[0xFF; KEY_BYTES]);
        assert_ne!(code[..0x4000], program[..0x4000]);
        assert_eq!(code[0x4000..], program[0x4000..]);
    }
}
