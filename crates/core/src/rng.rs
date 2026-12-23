//! The random number generator of the original game (routine at `0xDF8`).
//!
//! All the randomness of a fight comes from one shared sequence: from the time allowed
//! between the steps of a special move to the jitter of the hit sparks. Leaving out a single
//! use, even a cosmetic one, changes everything that comes after it.

/// State of the generator, the word at `0xFF82C4` in the original.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rng {
    state: u16,
}

impl Rng {
    /// The state set when the machine is turned on. Nothing sets it again.
    pub const POWER_ON: Self = Self { state: 0x01C3 };

    /// The generator after giving some numbers since the machine was turned on, as if something had
    /// been going on before.
    pub fn after(numbers: u16) -> Self {
        let mut rng = Self::POWER_ON;
        (0..numbers).for_each(|_| _ = rng.next());
        rng
    }

    /// Continues from a known state.
    pub const fn from_state(state: u16) -> Self {
        Self { state }
    }

    /// The current state.
    pub const fn state(self) -> u16 {
        self.state
    }

    /// The next number. The sequence never ends, so this is not an iterator.
    pub const fn next(&mut self) -> u8 {
        let [high, _] = self.state.wrapping_mul(3).to_be_bytes();
        let [_, low] = self.state.to_be_bytes();
        let number = low.wrapping_add(high);
        self.state = u16::from_be_bytes([high, number]);
        number
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_routine() {
        // Worked out by hand: 3 * 0x01C3 = 0x0549, and 0xC3 + 0x05 = 0xC8.
        let mut rng = Rng::POWER_ON;
        assert_eq!((rng.next(), rng.state()), (0xC8, 0x05C8));
        // The product overflows: 3 * 0xD620 = 0x28260, and 0x20 + 0x82 = 0xA2.
        let mut rng = Rng::from_state(0xD620);
        assert_eq!((rng.next(), rng.state()), (0xA2, 0x82A2));
    }

    #[test]
    fn can_start_later() {
        assert_eq!(Rng::after(0), Rng::POWER_ON);
        assert_eq!(Rng::after(1).state(), 0x05C8);
    }

    #[test]
    fn repeats_after_43534_numbers() {
        let mut rng = Rng::POWER_ON;
        let period = (1..=0x10000).find(|_| {
            rng.next();
            rng == Rng::POWER_ON
        });
        assert_eq!(period, Some(43_534));
    }
}
