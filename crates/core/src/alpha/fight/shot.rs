//! What players throw: projectiles.

mod kinds;
mod shadow;

pub(super) use kinds::{
    BALL, DOUBLE, FIRE, FIRE_X, FLAME, FRUIT, GLOVE, GRENADE, GROWING, HEAD, INFERNO, PALM, PSYCHO,
    REFLECT, SHADOW, SMALL_WAVE, SPARK, STAFF, STONE, SUPER_FLAME, TIGER, TORNADO, WHISTLE,
    WHOLE_CRUSHER,
};

use super::{
    Action, Player, Players, Random, View, effects,
    hits::{Source, Strike},
    player::Animation,
};
use crate::{
    DataError,
    alpha::{
        character::{Area, Frame, Motion, byte, long, word},
        secret::Secret,
    },
    rom::Memory,
};
use alloc::vec::Vec;
pub(super) use shadow::Trail;

/// Where the animations of each kind are.
const ANIMATIONS: u32 = 0x3_327A;

/// How many of them can come from each player.
const PLACES: u8 = 12;

/// How a player throws one. What has three numbers is for each strength.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Cast {
    pub(super) kind: u8,
    /// There can be some of a kind that differ (`$3`).
    pub(super) variant: u8,
    /// The strength is added to it.
    pub(super) number: u8,
    /// How many more times it can hit after the first one.
    pub(super) hits: [i16; 3],
    pub(super) class: Class,
    /// If it is not that of the attack.
    pub(super) damage: [u8; 3],
    /// After how many steps the damage starts to be less, and then every so many.
    pub(super) fades: [u8; 2],
}

impl Cast {
    /// One that hits once.
    pub(super) const fn new(kind: u8, number: u8, damage: u8) -> Self {
        Self {
            kind,
            variant: 0,
            number,
            hits: [0; 3],
            class: Class::Usual,
            damage: [damage; 3],
            fades: [2, 8],
        }
    }
}

/// What happens when it touches one of the other player (`$BD`).
#[allow(dead_code, reason = "for the characters that are left")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    /// Each of them can hit once less.
    Usual,
    /// It always ends.
    Weak,
    /// It sends others back, but not the strong ones.
    Returns,
    /// Of a super combo.
    Strong,
    /// It sends the strong ones back too.
    ReturnsStrong,
    /// As the usual ones, but nobody can send it back.
    Heavy,
    /// The same, and it always ends.
    HeavyWeak,
}

impl Class {
    fn always_ends(self) -> bool {
        matches!(self, Self::Weak | Self::HeavyWeak)
    }

    /// Whether it sends another one back (`0x24E10`).
    fn returns(self, other: Self) -> bool {
        match self {
            Self::Returns => matches!(other, Self::Usual | Self::Weak),
            Self::ReturnsStrong => matches!(other, Self::Usual | Self::Weak | Self::Strong),
            _ => false,
        }
    }
}

/// What a projectile is doing (`$4` to `$6`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flight {
    /// It starts in the next step.
    Start,
    /// It goes.
    Fly,
    /// It has hit something, and will go on. It has two parts, as those of the next one.
    Hit(bool),
    /// It is with something that sends it back, in one of the ways that there are.
    Returned(u8, bool),
    /// It has ended.
    End(bool),
    /// It is not there any more.
    Gone,
}

/// A projectile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shot {
    /// The table of the original where it is, which is that of who threw it, and its place there.
    pub place: [u8; 2],
    /// Whose it is.
    pub owner: u8,
    /// Whose side it is on.
    team: u8,
    /// Which one it is (`$2` and `$3`).
    pub kind: [u8; 2],
    /// The strength, and more (`$72`).
    pub number: u8,
    /// Place in the stage, with 16 bits of fraction.
    pub x: i32,
    /// Upwards, in the same way.
    pub y: i32,
    /// How it moves.
    pub motion: Motion,
    /// To where it goes.
    pub looks_right: bool,
    /// What is seen.
    pub animation: Animation,
    /// What it is doing.
    pub flight: Flight,
    /// It can hit.
    pub is_ready: bool,
    /// Where the one that had its place before was.
    last_column: i16,
    /// How many more times it can hit after the next one.
    pub hits: i16,
    /// What it takes, if it is not zero. It is less with the time.
    pub damage: u8,
    /// Steps until it is less, and each how many.
    fades: [u8; 2],
    class: Class,
    /// Steps left of something.
    wait: u8,
    /// For how many steps it goes, if it has a limit.
    goes: u8,
    /// The second one of the two parts of its flight, for those that have them.
    part: u8,
    /// How strong it is, for those that can be more or less, and how many times it has been sent back.
    charge: u8,
    turns: u8,
    /// It is not seen yet, so it does not touch anything: the fruit of *Blanka* and the ball of
    /// *M. Bison* in the step in which they start, and the bomb of *Rolento* until it has fallen.
    pub(in crate::alpha) is_unseen: bool,
    /// Where it goes to, or what goes with it.
    aim: [i32; 2],
    /// It has hit a player, or they have guarded it.
    has_touched: bool,
    /// It was thrown with style V active, and the second one waits these steps to start (`$DC`).
    is_free: bool,
    is_classic: bool,
    delay: u8,
    /// The shadow of a player does each blow once: the number of the last one (`$54`).
    last_blow: u8,
    /// The address of its boxes.
    boxes: u32,
    /// Where the one that it sends back is.
    met: [i32; 2],
}

impl Shot {
    /// The number of what it does in the original.
    pub fn numbers(&self) -> [u8; 3] {
        match self.flight {
            Flight::Start => [0, 0, 0],
            Flight::Fly if self.kind[0] == WHISTLE => [2, 0, 0],
            Flight::Fly => [2, 0, 2 * self.part],
            Flight::Hit(part) => [2, 2, 2 * u8::from(part)],
            Flight::Returned(how, part) => [2, how, 2 * u8::from(part)],
            Flight::End(part) if kinds::ends_as_acts(self.kind[0]) => [4, 0, 2 * u8::from(part)],
            Flight::End(_) if self.kind[0] == PSYCHO => [4, 0, 0],
            Flight::End(part) if matches!(self.kind[0], STONE | STAFF) => {
                [4, 2 * (u8::from(part) + self.part), 0]
            }
            Flight::End(part) => {
                let is_left = self.kind[0] == FRUIT && self.part == kinds::LEFT_ALONE;
                [4, 2 * u8::from(part) + 4 * u8::from(is_left), 0]
            }
            Flight::Gone => [6, 0, 0],
        }
    }

    /// The shadow that goes after them with style V, or a double of *Rose*, and which one of their palettes it has.
    pub(in crate::alpha) fn image(&self) -> Option<u8> {
        const FIRST: u8 = 3;
        match self.kind {
            [SHADOW, _] => Some(4),
            [DOUBLE, second] if matches!(self.flight, Flight::End(_)) => Some(FIRST + second),
            // They have two, one in each step.
            [DOUBLE, _] => Some(if self.turns & 1 != 0 { 0 } else { 4 }),
            _ => None,
        }
    }

    /// It is of fire, or one of a super combo of *Akuma* in half of the steps, so it has other colors (`0x72C0E` and `0x73860`).
    pub(in crate::alpha) fn is_burning(&self) -> bool {
        const FIRE: u8 = 0x16;
        match self.kind[0] {
            kinds::WAVE => self.number >= FIRE,
            kinds::AKUMA => self.flickers() && self.turns & 1 != 0,
            _ => false,
        }
    }

    fn flickers(&self) -> bool {
        const SUPER: u8 = 6;
        self.kind[0] == kinds::AKUMA && self.kind[1] >= SUPER
    }

    /// The column where its attack ends, before it (`0x31A04`).
    pub(super) fn front(&self, program: &Memory) -> Result<i16, DataError> {
        let start = self.list(program, 8)?;
        let area = Area::read(program, start + 32 * u32::from(self.animation.frame.attack))?;
        let ahead = area.x.wrapping_sub(area.width as i16);
        let ahead = if self.looks_right { ahead.wrapping_neg() } else { ahead };
        Ok(self.column().wrapping_add(ahead))
    }

    /// Whether it is seen at all (`0x1B4D0`).
    pub(in crate::alpha) fn is_seen(&self, view: &View) -> bool {
        self.flight != Flight::Gone && self.is_near(view)
    }

    /// The column where it is.
    pub fn column(&self) -> i16 {
        (self.x >> 16) as i16
    }

    fn ahead(&self, speed: i32) -> i32 {
        if self.looks_right { speed } else { -speed }
    }

    /// Starts one of the animations of its kind (`0x331D0`).
    fn show(&mut self, program: &Memory, index: u8) -> Result<(), DataError> {
        let list = long(program, ANIMATIONS + 4 * u32::from(self.kind[0]))?;
        let start = word(program, list + 2 * u32::from(index))?;
        self.animation = Animation::new(Frame::read(program, list + u32::from(start))?);
        Ok(())
    }

    fn go(&mut self) {
        self.x = self.x.wrapping_add(self.motion.x);
        self.y = self.y.wrapping_add(self.motion.y);
    }

    /// One of its lists of boxes. Some share those that are before them.
    pub(super) fn list(&self, program: &Memory, kind: u32) -> Result<u32, DataError> {
        let start = word(program, self.boxes + kind)? as i16;
        Ok(self.boxes.wrapping_add_signed(start.into()))
    }

    /// One of its boxes, for others to touch it.
    fn weak(&self, program: &Memory) -> Result<Option<Area>, DataError> {
        if self.image().is_some() {
            return Ok(None);
        }
        let index = byte(program, kinds::frames(self.kind[0]) + 4 * u32::from(self.boxes_index()))?;
        if index == 0 {
            return Ok(None);
        }
        let start = self.list(program, 0)?;
        Area::read(program, start + 8 * u32::from(index)).map(Some)
    }

    /// Those that are still carried push the other player (`0x25078`), or who carries them if the other one is at an
    /// edge.
    fn push(&mut self, program: &Memory, players: &mut Players) -> Result<(), DataError> {
        const ROWS: u32 = 6;
        let [owner, other] = players.couple(self.owner.into());
        if !self.is_carried() || !self.is_ready || other.is_in_air {
            return Ok(());
        }
        let index =
            byte(program, kinds::frames(self.kind[0]) + 4 * u32::from(self.boxes_index()) + 3)?;
        let Some(theirs) = other.boxes(program)?.push else { return Ok(()) };
        if index == 0 {
            return Ok(());
        }
        let start = self.list(program, ROWS)?;
        let area = Area::read(program, start + 8 * u32::from(index))?;
        let [[x, y], [other_x, other_y]] = [self.center(&area), other.center(&theirs)];
        if other_y.wrapping_sub(y).unsigned_abs() >= area.height + theirs.height {
            return Ok(());
        }
        let away = other_x.wrapping_sub(x);
        let over = (area.width + theirs.width) as i16 - away.wrapping_abs();
        if over <= 0 {
            return Ok(());
        }
        let over = i32::from(if away < 0 { -over } else { over }) << 16;
        if other.edge.is_none() {
            other.x += over;
        } else {
            owner.x -= over;
            self.x -= over;
        }
        Ok(())
    }

    fn boxes_index(&self) -> u8 {
        self.animation.frame.boxes
    }

    /// Its attack.
    fn strike(&self, program: &Memory) -> Result<Option<Strike>, DataError> {
        let index = u32::from(self.animation.frame.attack);
        if index == 0 {
            return Ok(None);
        }
        let start = self.list(program, 8)?;
        Strike::read(program, start + Strike::BYTES * index).map(Some)
    }

    /// Whether the original looks at what it touches, because it is near of what is seen.
    fn is_near(&self, view: &View) -> bool {
        const AROUND: i16 = 0x40;
        const WIDTH: u16 = 0x200;
        !self.is_unseen && self.column().wrapping_sub(view.x).wrapping_add(AROUND) as u16 <= WIDTH
    }

    /// What it does also when nothing moves because of a super combo.
    fn prepare(&mut self, program: &Memory, owner: &mut Player) -> Result<(), DataError> {
        if self.is_ready && self.damage != 0 {
            self.fade();
        }
        if self.flight == Flight::Start {
            self.flight = Flight::Fly;
            self.start(program, owner)?;
        }
        Ok(())
    }

    /// Goes on for a step.
    fn step(&mut self, program: &Memory, view: &View, owner: &mut Player) -> Result<(), DataError> {
        /// For how many steps it waits after it hits.
        const HIT: u8 = 2;
        const RETURNED: u8 = 0x18;
        /// In which of the steps left it is seen, when it goes into who sends it back.
        const SEEN: u32 = 0x249_2492;
        if matches!(self.flight, Flight::Returned(6 | 8, false)) && self.kind[0] != REFLECT {
            owner.made.push(effects::returned(owner, [self.x, self.y], false));
        }
        if self.stays_around(program, view, owner)?
            || self.sends_back(program, owner)?
            || self.go_as_spark(program, owner)?
            || self.go_as_fire(program, owner)?
            || self.go_as_stone(program, owner)?
            || self.go_as_tornado(program, owner)?
            || self.go_as_ball(program, view, owner)?
            || self.go_as_crusher(program, view)?
            || self.go_as_staff(program, view, owner)?
        {
            return Ok(());
        }
        match self.flight {
            Flight::Start | Flight::Gone => {}
            Flight::Fly => {
                if !self.fly(program)? {
                    if !kinds::is_seen_first(self.kind[0]) {
                        self.animation.step_as_shot(program)?;
                    }
                    if !self.is_near(view) {
                        self.flight = Flight::Gone;
                    }
                }
            }
            Flight::Hit(false) => {
                self.flight = Flight::Hit(true);
                // It waits for a step less, because the game does it twice.
                self.wait = HIT - u8::from(self.kind[0] == GROWING);
                self.has_hit(program)?;
                self.animation.step_as_shot(program)?;
            }
            Flight::Hit(true) => {
                self.wait -= 1;
                if self.wait == 0 {
                    self.is_ready = true;
                    self.flight = Flight::Fly;
                    self.part = (self.kind[0] == GROWING).into();
                }
                if kinds::goes_on(self.kind[0]) {
                    self.animation.step_as_shot(program)?;
                }
            }
            Flight::Returned(4, false) => {
                self.flight = Flight::Returned(4, true);
                self.wait = RETURNED;
                self.is_unseen = true;
                self.animation.step_as_shot(program)?;
            }
            Flight::Returned(4, true) => {
                self.wait = self.wait.wrapping_sub(1);
                if self.wait as i8 <= 0 && self.wait != 0 {
                    self.flight = Flight::Gone;
                }
                self.is_unseen = SEEN >> self.wait.min(0x1F) & 1 == 0;
                self.animation.step_as_shot(program)?;
            }
            Flight::Returned(how, false) => {
                self.flight = Flight::Returned(how, true);
                self.go_some_steps(owner);
                self.looks_right ^= true;
                self.wait = HIT;
                if let Some(next) = self.returned(how) {
                    self.show(program, next)?;
                } else {
                    self.animation.step_as_shot(program)?;
                }
            }
            Flight::Returned(how, true) => {
                self.wait = self.wait.wrapping_sub(1);
                // One of the ways takes another step.
                if self.wait == if how == 8 { 0xFF } else { 0 } {
                    self.is_ready = true;
                    self.flight = Flight::Fly;
                    self.part = 0;
                    self.motion.x = -self.motion.x;
                    self.motion.more_x = -self.motion.more_x;
                    self.motion.y = if how == 8 { self.returned_rise() } else { 0 };
                }
                self.animation.step_as_shot(program)?;
            }
            Flight::End(false) => {
                self.flight = Flight::End(true);
                self.end(program)?;
            }
            Flight::End(true) => {
                if self.has_ended() {
                    self.flight = Flight::Gone;
                }
                self.animation.step_as_shot(program)?;
            }
        }
        Ok(())
    }

    /// How fast it goes up when somebody sends it back in the last way.
    fn returned_rise(&self) -> i32 {
        match self.number / 2 {
            0 | 3 | 6 => 0x1_8000,
            1 | 4 | 7 => 0x2_0000,
            _ => 0x2_8000,
        }
    }

    /// It takes less after some steps (`0x32FDA`).
    fn fade(&mut self) {
        let [left, every] = &mut self.fades;
        if *left != 0 {
            *left -= 1;
            if *left != 0 {
                return;
            }
            *left = *every;
        }
        self.damage = (self.damage - 1).max(1);
    }

    /// It has touched something, and can hit once less.
    fn spend(&mut self, ends: bool) {
        self.is_ready = false;
        self.flight = Flight::Hit(false);
        if self.image().is_some() {
            return;
        }
        if !ends {
            self.hits -= 1;
        }
        if ends || self.hits < 0 {
            self.flight = Flight::End(false);
        }
    }

    /// Where its hits come from.
    fn source(&self) -> Source {
        Source {
            looks_right: self.looks_right,
            column: self.column(),
            is_shot: true,
            damage: self.damage,
            hits_all: false,
            is_free: self.is_free,
            is_shadow: self.image().is_some(),
            is_double: self.kind[0] == DOUBLE,
            is_classic: self.is_classic,
        }
    }
}

/// Where the projectiles that can hit somebody are.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Feared([Option<i16>; PLACES as usize]);

impl Feared {
    /// Whether one could hit soon who is in a column.
    pub(super) fn are_near(self, column: i16) -> bool {
        const NEAR: i16 = 0x50;
        self.0.iter().flatten().any(|shot| (-NEAR..NEAR).contains(&shot.wrapping_sub(column)))
    }
}

/// All the projectiles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shots {
    /// In the order of their places.
    all: Vec<Shot>,
    /// The places that each player has left. The next one is the last.
    places: [Vec<u8>; 2],
    /// Where the last one of each place was. The next one starts with the fractions.
    rests: [[[i32; 2]; PLACES as usize]; 2],
    /// Where the players have been, for their shadows.
    trails: [Trail; 3],
    /// The place of the last one of each player, until any of theirs ends (`$A4`).
    last: [Option<[u8; 2]>; 3],
}

impl Default for Shots {
    fn default() -> Self {
        let places = || (0..PLACES).collect();
        Self {
            all: Vec::new(),
            places: [places(), places()],
            rests: [[[0; 2]; PLACES as usize]; 2],
            trails: Default::default(),
            last: [None; 3],
        }
    }
}

impl Shots {
    /// With these places left, for comparisons.
    pub fn resume(&mut self, places: [Vec<u8>; 2], rests: [[[i32; 2]; PLACES as usize]; 2]) {
        *self = Self { places, rests, ..Self::default() };
    }

    /// Those that there are, from the first place of the first player.
    /// How the players were in the last steps.
    pub(super) fn trails(&self) -> &[Trail; 3] {
        &self.trails
    }

    /// All of them.
    pub fn iter(&self) -> impl Iterator<Item = &Shot> {
        self.all.iter()
    }

    /// The last one that a player has thrown, if none of theirs has ended since.
    pub(super) fn last_of(&self, player: u8) -> Option<&Shot> {
        let place = self.last[usize::from(player)]?;
        self.all.iter().find(|shot| shot.place == place)
    }

    /// The stone that a player has thrown, also while it breaks.
    pub(super) fn stone_of(&self, player: u8) -> Option<&Shot> {
        let is_it = |shot: &&Shot| {
            shot.owner == player && shot.kind[0] == STONE && shot.flight != Flight::Gone
        };
        self.all.iter().find(is_it)
    }

    /// Whether the computer still knows of the last one of a player.
    pub fn is_known(&self, player: usize) -> bool {
        self.last.get(player).is_some_and(Option::is_some)
    }

    /// Those of the other player.
    pub(super) fn feared(&self, team: u8) -> Feared {
        let mut feared = Feared::default();
        let theirs = self.all.iter().filter(|shot| shot.is_ready && shot.team != team);
        for (place, shot) in feared.0.iter_mut().zip(theirs) {
            // The mirror of *Rose* does not say where it is until it moves.
            let is_new = shot.kind[0] == REFLECT && shot.flight == Flight::Start;
            *place = Some(if is_new { shot.last_column } else { shot.column() });
        }
        feared
    }

    /// A player throws one. There is a limit.
    pub(super) fn add(&mut self, by: &mut Player, cast: &Cast) {
        self.add_numbered(by, cast, 0);
    }

    /// The same, one of many. Says whether there was a place for it.
    ///
    /// With style V active there is another one after some steps, if it is still active then.
    pub(super) fn add_numbered(&mut self, by: &mut Player, cast: &Cast, number: u8) -> bool {
        let is_there = self.add_later(by, cast, number, 0);
        let wait = by.shadow_wait;
        if is_there
            && kinds::comes_twice([cast.kind, cast.variant])
            && by.shadows.is_some_and(|shadows| shadows.steps >= wait.into())
        {
            self.add_later(by, cast, number, wait);
        }
        is_there
    }

    fn add_later(&mut self, by: &mut Player, cast: &Cast, number: u8, delay: u8) -> bool {
        let side = usize::from(by.team);
        let Some(place) = self.places[side].pop() else { return false };
        let strength = usize::from(by.last_strength / 2).min(2);
        let rest = self.rests[side][usize::from(place)];
        let shot = Shot {
            place: [side as u8, place],
            owner: by.side,
            team: by.team,
            kind: [cast.kind, cast.variant],
            number: cast.number.wrapping_add(by.last_strength),
            x: by.x & !0xFFFF | rest[0] & 0xFFFF,
            y: by.y & !0xFFFF | rest[1] & 0xFFFF,
            last_column: (rest[0] >> 16) as i16,
            motion: Motion::default(),
            looks_right: by.looks_right,
            animation: by.animation,
            flight: Flight::Start,
            is_ready: true,
            hits: cast.hits[strength],
            damage: cast.damage[strength],
            fades: cast.fades,
            class: cast.class,
            wait: 0,
            goes: number,
            part: 0,
            charge: by.charge,
            turns: 0,
            is_unseen: delay != 0,
            aim: [0; 2],
            has_touched: false,
            is_free: by.doing.is_free,
            is_classic: by.is(Secret::Classic),
            delay,
            last_blow: 0,
            boxes: 0,
            met: [0; 2],
        };
        if kinds::is_counted(cast.kind) {
            by.shots += 1;
            self.last[usize::from(by.side)] = Some(shot.place);
        }
        let at = self.all.partition_point(|one| one.place < shot.place);
        self.all.insert(at, shot);
        true
    }

    /// The second half of a step, once the players have pushed each other.
    pub(super) fn bounce(&mut self, players: &Players, is_frozen: bool) {
        for shot in &mut self.all {
            shot.bounce(players, is_frozen);
        }
    }

    /// Goes on for a step (`0x32E9C`).
    pub(super) fn step(
        &mut self,
        program: &Memory,
        players: &mut Players,
        view: &View,
        random: &mut Random,
        is_frozen: bool,
    ) -> Result<(), DataError> {
        for (player, trail) in players.all().zip(&mut self.trails) {
            trail.add(player);
        }
        for shot in &mut self.all {
            let owner = &players[usize::from(shot.owner)];
            if shot.delay != 0 && matches!(owner.action, Action::Hurt(_) | Action::Held { .. }) {
                shot.delay = 0;
                shot.flight = Flight::Gone;
            }
        }
        self.all.retain(|shot| {
            let is_gone = shot.is_gone();
            if is_gone {
                let [side, place] = shot.place;
                self.places[usize::from(side)].push(place);
                self.rests[usize::from(side)][usize::from(place)] = [shot.x, shot.y];
                let owner = &mut players[usize::from(shot.owner)];
                if kinds::is_counted(shot.kind[0]) {
                    owner.shots = owner.shots.wrapping_sub(1);
                    if owner.shots == 0 {
                        self.last[usize::from(shot.owner)] = None;
                    }
                }
                if shot.kind[0] == DOUBLE {
                    owner.doubles -= 1;
                }
                shot.tell(owner);
            }
            !is_gone
        });
        let before: Vec<_> = self.all.iter().map(|shot| shot.flight).collect();
        self.go_on(program, players, view, random, is_frozen)?;
        for (shot, before) in self.all.iter().zip(before) {
            let ends = match shot.flight {
                Flight::End(true) => before != shot.flight,
                Flight::Gone => before == Flight::End(false) && shot.kind != kinds::KNIFE,
                _ => false,
            };
            if ends && kinds::is_forgotten_soon(shot.kind[0]) {
                self.last[usize::from(shot.owner)] = None;
            }
        }
        Ok(())
    }

    fn go_on(
        &mut self,
        program: &Memory,
        players: &mut Players,
        view: &View,
        random: &mut Random,
        is_frozen: bool,
    ) -> Result<(), DataError> {
        for shot in &mut self.all {
            if shot.delay != 0 {
                shot.delay -= 1;
                continue;
            }
            if shot.image().is_some() {
                let owner = usize::from(shot.owner);
                shot.go_as_shadow(program, &players[owner], &self.trails[owner])?;
                continue;
            }
            if shot.flight == Flight::Start {
                shot.is_unseen = false;
            }
            if shot.kind[0] == FRUIT {
                shot.go_as_fruit(program, players, view, random, is_frozen)?;
                continue;
            }
            if shot.flickers() && !matches!(shot.flight, Flight::End(_)) {
                shot.turns ^= 1;
            }
            let theirs = players[players.other_of(shot.owner.into())].x;
            let owner = &mut players[usize::from(shot.owner)];
            if shot.go_as_grenade(program, view, random, owner, is_frozen)?
                || shot.go_as_whistle(program, is_frozen)?
            {
                continue;
            }
            let owner = &mut players[usize::from(shot.owner)];
            let waits = shot.waits_to_go();
            if shot.kind[0] == PSYCHO {
                shot.is_unseen = waits;
            }
            if shot.flight == Flight::Start {
                shot.take_aim(program, theirs)?;
                shot.come_from_behind(view);
            }
            shot.prepare(program, owner)?;
            shot.tell(owner);
            if !is_frozen
                && shot.is_struck(program, &players[players.other_of(shot.owner.into())])?
            {
                shot.flight = Flight::End(false);
                if shot.kind[0] == STAFF {
                    shot.go_as_blade();
                }
                shot.animation.step_as_shot(program)?;
                if !shot.is_near(view) {
                    shot.flight = Flight::Gone;
                }
                continue;
            }
            let owner = &mut players[usize::from(shot.owner)];
            let goes_on = shot.always_goes_on(owner);
            if is_frozen && !goes_on {
                shot.starts_to_end_still();
            }
            if (!is_frozen || goes_on) && !waits {
                shot.step(program, view, owner)?;
                shot.push(program, players)?;
            }
        }
        Ok(())
    }

    /// Those of a player touch those of the other one (`0x24D6C`).
    pub(super) fn meet(
        &mut self,
        program: &Memory,
        players: &mut Players,
        view: &View,
    ) -> Result<(), DataError> {
        let of = |owner: usize, all: &[Shot]| {
            let is_there = |shot: &Shot| usize::from(shot.team) == owner && shot.is_near(view);
            (0..all.len()).filter(|one| is_there(&all[*one])).collect::<Vec<_>>()
        };
        let others = of(1, &self.all);
        for one in of(0, &self.all) {
            for &other in &others {
                let [a, b] = [&self.all[one], &self.all[other]];
                if !a.is_ready {
                    break;
                }
                if !b.is_ready {
                    continue;
                }
                let Some(area) = a.weak(program)? else { break };
                let Some(their_area) = b.weak(program)? else { continue };
                if !touches(a, &area, b, &their_area) {
                    continue;
                }
                let [a_class, b_class] = [a.class, b.class];
                if a_class.returns(b_class) || b_class.returns(a_class) {
                    let (from, to) =
                        if a_class.returns(b_class) { (one, other) } else { (other, one) };
                    let how = Flight::Returned(4 + self.all[from].number, false);
                    let (owner, team) = (self.all[from].owner, self.all[from].team);
                    for shot in [from, to] {
                        self.all[shot].is_ready = false;
                        self.all[shot].flight = how;
                    }
                    // It counts for its new owner (`0x24F64`).
                    let before = self.all[to].owner;
                    let left = players[usize::from(before)].shots.wrapping_sub(1);
                    players[usize::from(before)].shots = left;
                    if left == 0 {
                        self.last[usize::from(before)] = None;
                    }
                    players[usize::from(owner)].shots += 1;
                    self.last[usize::from(owner)] = Some(self.all[to].place);
                    (self.all[to].owner, self.all[to].team) = (owner, team);
                    self.all[from].met = [self.all[to].x, self.all[to].y];
                } else {
                    self.all[one].spend(a_class.always_ends());
                    self.all[other].spend(b_class.always_ends());
                }
                break;
            }
        }
        Ok(())
    }

    /// Takes them out one by one, so as to see whom they touch.
    pub(super) fn of(&mut self, team: usize) -> impl Iterator<Item = &mut Shot> {
        self.all.iter_mut().filter(move |shot| usize::from(shot.team) == team)
    }
}

/// What a projectile does to who it touches.
impl Shot {
    /// The attack, if it can hit now, and where it comes from.
    pub(super) fn attack(
        &self,
        program: &Memory,
        view: &View,
    ) -> Result<Option<(Strike, Source)>, DataError> {
        if !self.is_ready || !self.is_near(view) {
            return Ok(None);
        }
        Ok(self.strike(program)?.map(|strike| (strike, self.source())))
    }

    /// Where the middle of an area of it is.
    pub(super) fn center(&self, area: &Area) -> [i16; 2] {
        let x = if self.looks_right { area.x.wrapping_neg() } else { area.x };
        [self.column().wrapping_add(x), ((self.y >> 16) as i16).wrapping_add(area.y)]
    }

    /// It has hit a player, who may have avoided it.
    pub(super) fn has_touched(&mut self, is_avoided: bool) {
        if self.kind[0] == DOUBLE {
            // It looks at whether it has touched them in its next step.
            self.has_touched |= !is_avoided;
            return;
        }
        self.is_ready = false;
        if !is_avoided {
            self.has_touched = true;
            self.spend(false);
        }
    }
}

fn touches(one: &Shot, area: &Area, other: &Shot, their_area: &Area) -> bool {
    let [[x, y], [other_x, other_y]] = [one.center(area), other.center(their_area)];
    x.wrapping_sub(other_x).unsigned_abs() <= area.width.wrapping_add(their_area.width)
        && y.wrapping_sub(other_y).unsigned_abs() <= area.height.wrapping_add(their_area.height)
}

#[cfg(test)]
mod tests {
    use super::{
        super::tests::{program, start},
        *,
    };

    fn cast(hits: i16) -> Cast {
        Cast { hits: [hits; 3], ..Cast::new(kinds::WAVE, 4, 10) }
    }

    /// One that has started, and nothing else.
    fn shot(hits: i16) -> Shot {
        let mut fight = start(&program());
        fight.shots.add(&mut fight.players[0], &cast(hits));
        let mut shot = fight.shots.all.remove(0);
        shot.flight = Flight::Fly;
        shot
    }

    #[test]
    fn it_takes_less_with_the_time() {
        let mut shot = shot(0);
        let damage = core::array::from_fn(|_| {
            shot.fade();
            shot.damage
        });
        assert_eq!(damage, [10, 9, 9, 9, 9, 9, 9, 9, 9, 8]);
        for _ in 0..100 {
            shot.fade();
        }
        assert_eq!(shot.damage, 1);
    }

    #[test]
    fn it_ends_when_it_cannot_hit_any_more() {
        let mut shot = shot(1);
        shot.spend(false);
        assert_eq!((shot.flight, shot.is_ready), (Flight::Hit(false), false));
        shot.spend(false);
        assert_eq!(shot.flight, Flight::End(false));
        let mut shot = self::shot(5);
        shot.spend(true);
        assert_eq!(shot.flight, Flight::End(false));
        shot = self::shot(5);
        shot.has_touched(true);
        assert_eq!((shot.flight, shot.is_ready), (Flight::Fly, false));
    }

    #[test]
    fn some_send_others_back() {
        assert!(Class::Returns.returns(Class::Weak) && !Class::Returns.returns(Class::Strong));
        assert!(Class::ReturnsStrong.returns(Class::Strong));
        assert!(!Class::ReturnsStrong.returns(Class::Heavy));
        assert!(!Class::Usual.returns(Class::Usual));
    }

    #[test]
    fn each_player_has_some_places() {
        let program = program();
        let mut fight = start(&program);
        let [first, second] = &mut *fight.players;
        for _ in 0..PLACES + 3 {
            fight.shots.add(first, &cast(0));
        }
        fight.shots.add(second, &cast(0));
        assert_eq!((first.shots, second.shots), (PLACES, 1));
        assert!(fight.shots.all.is_sorted_by_key(|shot| shot.place));
        // A place can be used again after what was there has gone.
        fight.shots.all[3].flight = Flight::Gone;
        let place = fight.shots.all[3].place[1];
        fight
            .shots
            .step(&program, &mut fight.players, &fight.view, &mut fight.random, true)
            .unwrap();
        assert_eq!(fight.players[0].shots, PLACES - 1);
        assert_eq!(fight.shots.places[0], [place]);
    }

    #[test]
    fn those_of_the_other_one_are_feared() {
        let mut fight = start(&program());
        fight.shots.add(&mut fight.players[0], &cast(0));
        let column = fight.players[0].column();
        assert!(fight.shots.feared(1).are_near(column + 0x40));
        assert!(!fight.shots.feared(1).are_near(column + 0x60));
        assert!(!fight.shots.feared(0).are_near(column));
    }

    #[test]
    fn a_new_mirror_is_feared_where_the_last_one_of_its_place_was() {
        let mut fight = start(&program());
        let last = fight.shots.places[0].last().copied().unwrap();
        fight.shots.rests[0][usize::from(last)] = [0x123 << 16, 0];
        fight.shots.add(&mut fight.players[0], &Cast::new(REFLECT, 0, 0));
        assert!(fight.shots.feared(1).are_near(0x123));
        fight.shots.all[0].flight = Flight::Fly;
        assert!(!fight.shots.feared(1).are_near(0x123));
        assert!(fight.shots.feared(1).are_near(fight.players[0].column()));
    }

    #[test]
    fn fruit_stays_on_the_floor_until_it_disappears() {
        let program = program();
        let mut fight = start(&program);
        let cast = Cast { variant: 2, ..Cast::new(FRUIT, 0, 0) };
        fight.shots.add(&mut fight.players[0], &cast);
        assert_eq!(fight.players[0].shots, 0);
        let step = |fight: &mut super::super::Fight, is_frozen| {
            let super::super::Fight { shots, players, view, random, .. } = fight;
            shots.step(&program, players, view, random, is_frozen).unwrap();
        };
        step(&mut fight, false);
        let high = fight.shots.all[0].y;
        step(&mut fight, true);
        assert_eq!((fight.shots.all[0].part, fight.shots.all[0].y), (0, high));
        for _ in 0..150 {
            step(&mut fight, false);
        }
        // Nobody has hit it, and it cannot hit anybody.
        let fruit = &fight.shots.all[0];
        assert_eq!((fruit.part, fruit.is_ready), (2, false));
        assert!(fruit.y < high);
        for _ in 0..250 {
            step(&mut fight, false);
        }
        assert!(fight.shots.all.is_empty());
        assert_eq!(fight.shots.places[0].len(), usize::from(PLACES));
    }
}
