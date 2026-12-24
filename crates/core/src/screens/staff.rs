//! Who made *Champion Edition* (`0xB110` there): their names go up in front of four fights in which the computer
//! plays with both. Only who lost some round sees them. *Super Street Fighter II* has eight (`0x12888` there).

use super::{ending::SIGN_STAGE, names::Names, roll::NAMES_COLORS};
use crate::{
    DataError,
    fight::{
        BALROG, BISON, BLANKA, CAMMY, CHUN_LI, Character, DEE_JAY, DHALSIM, FEI_LONG, Fight, GUILE,
        HAWK, HONDA, KEN, RYU, SAGAT, VEGA, ZANGIEF,
    },
    palette::{self, Rgb, SPRITE_PALETTES},
    rng::Rng,
    rom::Program,
    stage::{self, Stage},
};
use alloc::vec::Vec;

/// What is heard.
pub(super) const MUSIC: u16 = 0x8D;

/// Who fights, and in which stage (`0xB222` there).
const FIGHTS: [([Character; 2], u32); 4] = [
    ([BLANKA, CHUN_LI], stage::CHUN_LI),
    ([DHALSIM, HONDA], stage::DHALSIM),
    ([ZANGIEF, GUILE], stage::ZANGIEF),
    ([RYU, KEN], stage::KEN),
];
const SUPER_FIGHTS: [([Character; 2], u32); 8] = [
    ([DHALSIM, HONDA], stage::DHALSIM),
    ([GUILE, SAGAT], stage::SAGAT),
    ([ZANGIEF, HAWK], stage::ZANGIEF),
    ([CAMMY, VEGA], stage::VEGA),
    ([FEI_LONG, BALROG], stage::FEI_LONG),
    ([BLANKA, CHUN_LI], stage::CHUN_LI),
    ([BISON, DEE_JAY], stage::BISON),
    ([RYU, KEN], stage::KEN),
];
/// Steps of each fight.
const STEPS: u32 = 0x438;
const SUPER_STEPS: u32 = 0x239;
/// Frames until the first step, which only shows them, and then until the next one. The rest have one step each.
const START: u32 = 3;
const PAUSE: u32 = 2;
/// Frames from the last step until another fight is there. The first one takes less.
const LEAVE: u32 = 45;
/// The same after the last one.
const LAST_LEAVE: u32 = 47;
const SUPER_LAST_LEAVE: u32 = 179;
/// When the names start to go away at the end of *Super Street Fighter II*, and the frames of each level.
const NAMES_LEAVE: u32 = 120;
const NAMES_LEAVE_STEP: u32 = 4;
/// The light goes before what it shows.
const AHEAD: u32 = 2;
const SUPER_AHEAD: u32 = 1;
/// The highest level of the light, which is not that of the rest of the game, and the frames that each one lasts when it comes and when it goes away.
const FULL_LIGHT: u32 = 12;
const COME_STEP: u32 = 4;
const LEAVE_STEP: u32 = 3;

/// Where the farthest layer is in *Super Street Fighter II* (`0x12A14` there).
const FAR: i16 = 0x1C0;
const FAR_OF_FEI_LONG: i16 = 0x168;
/// Frames until the names start in *Super Street Fighter II*.
const SUPER_FIRST_WAIT: u32 = 9;
/// Frames that they stop before each fight, and those in which they go up a pixel.
const NAMES_WAIT: u32 = 2;
const RISE: u32 = 3;
pub(super) struct Staff {
    fights: &'static [([Character; 2], u32)],
    steps_of_each: u32,
    is_super: bool,
    last_leave: u32,
    /// Frames that the light goes before when it leaves.
    ahead: u32,
    /// Frames until the names start.
    first_wait: u32,
    fight: usize,
    /// Frames of the fight, and those since its last step.
    time: u32,
    steps: u32,
    after: u32,
    names: Names,
    colors: Vec<[Rgb; 16]>,
}

impl Staff {
    pub fn new(program: &Program) -> Result<Self, DataError> {
        let is_super = program.is_super();
        let stage = if is_super { NAMES_COLORS } else { SIGN_STAGE };
        Ok(Self {
            fights: if is_super { &SUPER_FIGHTS } else { &FIGHTS },
            ahead: if is_super { SUPER_AHEAD } else { AHEAD },
            is_super,
            last_leave: if is_super { SUPER_LAST_LEAVE } else { LAST_LEAVE },
            first_wait: if is_super { SUPER_FIRST_WAIT } else { START },
            steps_of_each: if is_super { SUPER_STEPS } else { STEPS },
            fight: 0,
            time: 0,
            steps: 0,
            after: 0,
            names: Names::new(program, RISE),
            colors: palette::stage_layer(program, stage, 0)?,
        })
    }

    /// The last fight has just ended.
    pub fn is_leaving(&self) -> bool {
        self.is_last() && self.after == 1
    }

    fn is_last(&self) -> bool {
        self.fight + 1 == self.fights.len()
    }

    pub fn light(&self) -> Option<u32> {
        // It comes a frame before the first time in *Super Street Fighter II*.
        let early = u32::from(self.is_super && self.fight == 0);
        self.time.checked_sub(START)?;
        let gone = (self.steps + self.after + self.ahead).saturating_sub(self.steps_of_each);
        ((self.time + early) / COME_STEP).min(FULL_LIGHT).checked_sub(gone.div_ceil(LEAVE_STEP))
    }

    /// Advances a frame, with the last colors before. Returns whether they have ended.
    pub fn step(
        &mut self,
        program: &Program,
        fight: &mut Fight,
        stage: &mut Stage,
        colors: &mut [[Rgb; 16]; SPRITE_PALETTES],
        last: &[[Rgb; 16]; SPRITE_PALETTES],
    ) -> Result<bool, DataError> {
        let clock = fight.clock;
        let has_ended = self.advance(program, fight, stage, colors, last)?;
        if self.is_super {
            // It does not wait for the next fight.
            fight.clock = clock.wrapping_add(1);
        }
        Ok(has_ended)
    }

    fn advance(
        &mut self,
        program: &Program,
        fight: &mut Fight,
        stage: &mut Stage,
        colors: &mut [[Rgb; 16]; SPRITE_PALETTES],
        last: &[[Rgb; 16]; SPRITE_PALETTES],
    ) -> Result<bool, DataError> {
        self.time += 1;
        // They wait while the next fight is made ready, and stop with the last one.
        let is_ready = self.fight > 0 || self.time > self.first_wait;
        let wait = if self.is_super { 0 } else { NAMES_WAIT };
        let end = if self.is_last() { 1 } else { LEAVE - wait };
        if is_ready && self.after < end {
            self.names.step(program)?;
        }
        if self.steps == self.steps_of_each {
            self.after += 1;
            if self.is_last() || self.after < LEAVE - u32::from(self.fight == 0 || self.is_super) {
                return Ok(self.is_last() && self.after >= self.last_leave);
            }
            (self.fight, self.time, self.steps, self.after) = (self.fight + 1, 0, 0, 0);
            return Ok(false);
        }
        if self.time < START || (START + 1..START + PAUSE).contains(&self.time) {
            return Ok(false);
        }
        if self.steps == 0 {
            let (characters, number) = self.fights[self.fight];
            let Some(rank) = fight.rank() else { return Ok(true) };
            *fight = Fight::show(characters, number, rank, fight);
            *stage = if program.is_super() {
                for player in &mut fight.fighters {
                    player.outfit = outfit(&mut fight.rng);
                }
                // The last fight had two rounds or more, and this is not forgotten.
                fight.remember_last_round(2);
                let far = if number == stage::FEI_LONG { FAR_OF_FEI_LONG } else { FAR };
                Stage::behind_names(program, number, fight.camera.x, far)?
            } else {
                Stage::still(program, number)?
            };
            // Those of the stage stay as before.
            colors.clone_from(last);
            fight.dress(program, colors)?;
        }
        self.steps += 1;
        fight.advance(program, [0; 2], colors)?;
        if program.is_super() {
            let camera = (fight.camera.x, fight.camera.y);
            stage.step(program, camera, false, true, fight.shown())?;
        }
        Ok(false)
    }

    /// What the names have in a pixel of the screen.
    pub fn pixel(&self, graphics: &[u8], x: usize, y: usize) -> Option<Rgb> {
        let color = self.names.pixel(graphics, &self.colors, x, y)?;
        if !self.is_super || !self.is_last() {
            return Some(color);
        }
        let Some(gone) = self.after.checked_sub(NAMES_LEAVE) else { return Some(color) };
        let light = 14_u32.saturating_sub(gone / NAMES_LEAVE_STEP);
        Some(color.map(|channel| (u32::from(channel) * (15 + 2 * light) / 45) as u8))
    }
}

/// What somebody wears in *Super Street Fighter II* (`0x12B96` there): any but the last one of its eight.
fn outfit(rng: &mut Rng) -> u8 {
    loop {
        let choice = rng.next() & 7;
        if choice > 0 {
            return choice - 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn staff() -> Staff {
        Staff::new(&Program::champion(vec![0; 0x12_0000])).unwrap()
    }

    #[test]
    fn the_light_goes_before_the_fight_ends() {
        let mut staff = staff();
        assert_eq!(staff.light(), None);
        staff.time = START;
        assert_eq!(staff.light(), Some(0));
        (staff.time, staff.steps) = (500, STEPS - AHEAD);
        assert_eq!(staff.light(), Some(FULL_LIGHT));
        staff.steps += 1;
        assert_eq!(staff.light(), Some(FULL_LIGHT - 1));
        (staff.steps, staff.after) = (STEPS, 40);
        assert_eq!(staff.light(), None);
    }

    #[test]
    fn there_are_eight_fights_in_super_and_the_names_leave_with_the_last_one() {
        let program = Program::super_game(vec![0; 0x22_0000]);
        let mut staff = Staff::new(&program).unwrap();
        assert_eq!((staff.fights.len(), staff.steps_of_each), (8, SUPER_STEPS));
        // It has some light a frame before the first time.
        staff.time = (START + COME_STEP).next_multiple_of(COME_STEP) - 1;
        let first = staff.light();
        staff.fight = 1;
        assert!(staff.light() < first);
        (staff.fight, staff.steps, staff.after) = (6, SUPER_STEPS, 1);
        assert!(!staff.is_leaving());
        staff.fight = 7;
        assert!(staff.is_leaving());
    }

    #[test]
    fn nobody_wears_the_last_outfit() {
        let mut rng = Rng::POWER_ON;
        let mut seen = [0; 8];
        (0..500).for_each(|_| seen[usize::from(outfit(&mut rng))] += 1);
        assert!(seen[..7].iter().all(|times| *times > 0));
        assert_eq!(seen[7], 0);
    }
}
