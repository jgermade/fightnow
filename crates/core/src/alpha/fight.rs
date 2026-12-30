//! The fights: for now, how two players move in the stage.
//!
//! In each step the players go first, one after the other, then the view follows them, and in the end they
//! push each other.

mod accessories;
mod blows;
mod computer;
pub(in crate::alpha) mod effects;
mod end;
mod glow;
mod hits;
mod hold;
mod hurt;
mod intro;
mod knife;
mod looks;
mod meet;
mod motion;
mod moves;
mod own;
mod player;
mod players;
mod round;
mod script;
mod shot;
mod special;
mod training;
mod view;
mod worn;

pub use blows::{Blow, Buttons};
pub use computer::{Computer, LEVELS};
use computer::{Threat, Whole};
pub use effects::{Effect, Effects};
pub use end::End as RoundEnd;
pub use hits::{GUARDED, Guard, HEALTH, Strike, Stun};
pub use hold::From;
pub use hurt::{End, Harm, Hurt, Roll};
pub use knife::{Hand, Knife};
pub use motion::Progress;
pub use own::Own;
pub use player::{Action, Animation, Controls, Jump, Player, Waits};
pub use players::Players;
pub(super) use round::LAST as LAST_ROUND;
pub use round::{Finish, Phase, Round, Winner};
pub use special::Special;
pub use view::View;
pub use worn::{Loose, Worn};

use accessories::Accessories;

pub(super) use accessories::Accessory;

use super::{
    character::{self, Character, Way},
    hud::{self, Hud, Partner, Shown},
    score::{self, Rest, Tally},
    secret::Secret,
    signs::{Call, Count, Cue, End as Ended, Says, Signs},
    sound,
    stage::{Around, Ending, Stage},
};
use crate::{DataError, rom::Memory, sound::second::Order};
use alloc::vec::Vec;
use hold::Link;
pub use shot::{Flight, Shot, Shots};

/// Where the characters stand, and the lowest place where they can be.
pub const FLOOR: i32 = 0x28 << 16;
/// The middle of the stage, and how far from it they start. They come from farther (`0x2BFE0`), and some of them do not
/// stop exactly there.
const MIDDLE: i32 = 0x280 << 16;
const START: i32 = 0x60 << 16;

/// What the stick of a player says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stick {
    /// To the right of the screen.
    pub right: bool,
    /// To the left.
    pub left: bool,
    /// Downwards.
    pub down: bool,
    /// Upwards.
    pub up: bool,
}

/// Which of the steps of a picture it is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Turn {
    /// The only one, which is what there is most times.
    #[default]
    Only,
    /// The first one of two, which is not seen (`$118`).
    Unseen,
    /// The second one (`$134`).
    Extra,
}

/// What hides the stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cover {
    /// Only a color.
    Color(u16),
    /// The rays of a last blow, by their number (`$12B`).
    Burst(u8),
}

/// When all the colors are white, which is only for a picture or two. The game changes where they are (`0x128C`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct White {
    /// The last picture that there have been steps for.
    picture: u8,
    /// It has been white from its start, because of the one before.
    is_going_on: bool,
    /// Something has made it white in this step, or in another one for the same picture (`$48`).
    pub is_new: bool,
    /// It is going to be so from the next picture on (`$20`).
    pub stays: bool,
}

impl White {
    /// There can be more than a step for a picture.
    fn start(&mut self, picture: u8) {
        if picture != self.picture {
            *self = Self { picture, is_going_on: self.stays, is_new: false, stays: self.stays };
        }
    }

    /// Whether there is only white in the picture.
    pub fn is_seen(self) -> bool {
        self.is_going_on || self.is_new
    }
}

/// A fight between two players.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fight {
    /// The first one starts at the left.
    pub players: Players,
    /// What the third one is asked to do, if a person plays with them.
    pub friend: Controls,
    /// What is seen of the stage.
    pub view: View,
    /// Who goes first is decided at random in each step.
    pub random: Random,
    /// What they have thrown.
    pub shots: Shots,
    /// The lights and the dust.
    pub effects: Effects,
    /// What *Cody* can take from the floor.
    pub knife: Option<Knife>,
    /// The claw and the mask of each player who is *Vega*.
    pub worn: [Option<Worn>; 3],
    /// What the players wear that is drawn apart from them.
    pub(super) accessories: [Accessories; 3],
    /// Steps left for which the stage is hidden because a guard has broken (`$170`).
    pub flash: u8,
    /// The clock, and how the round ends.
    pub round: Round,
    /// Random numbers that something else takes in the next step before the blows are looked at, such as things of the
    /// stage that are not done here. It is for comparisons.
    pub others_take: u8,
    /// For how long the picture has started to shake in this step, if it has (`$123`).
    pub shakes: Option<u8>,
    /// For how much longer it does from the next one, because something has fallen.
    pub shakes_more: u8,
    /// When the whole picture is white.
    pub white: White,
    /// The big texts, which say how the round goes on.
    pub signs: Signs,
    /// The first blow of the round has been told (`$135`).
    pub has_first: bool,
    /// The bars.
    pub hud: Hud,
    /// The points for the last round, once they are told.
    pub tally: Option<Tally>,
    /// What who has won recovers, if it is one of those, and the health that they have then.
    pub rest: Option<(Rest, i16)>,
    /// The texts have already said that they can fight, and who has won.
    are_called: bool,
    /// The round that the texts have to say, once both of them have come in.
    waits_for: Option<u8>,
    is_told: bool,
    /// The buttons that they had in the last step.
    held: [u8; 2],
    /// Neither the bars nor the big texts are seen (`$8F`).
    pub hides_signs: bool,
    /// What the sound board has been asked for, until somebody takes it.
    pub sounds: Vec<Order>,
}

impl Fight {
    /// How somebody plays, before a round and after knowing its number.
    pub fn play_in(&mut self, side: usize, secret: Secret) {
        self.players[side].play_in(secret);
        if secret == Secret::Mazi {
            self.round.give(side);
        }
    }

    /// Before a round between two people, some help for who has won less of them (`0x2036A`).
    pub fn help_loser(&mut self, program: &Memory) -> Result<(), DataError> {
        const HELP: u32 = Memory::encrypted(0x2_039C);
        let more = character::byte(program, HELP + u32::from(self.random.roll() & 0xF))?;
        let loser = match self.round.wins {
            [one, two] if one == two => return Ok(()),
            [one, two] => usize::from(one > two),
        };
        self.players[loser].level = player::PERSON_LEVEL + more;
        Ok(())
    }

    /// Two characters that are ready.
    pub fn new(program: &Memory, characters: [Character; 2]) -> Result<Self, DataError> {
        let [first, second] = characters;
        let mut players = [
            Player::new(program, first, MIDDLE - START, true)?,
            Player::new(program, second, MIDDLE + START, false)?,
        ];
        for player in &mut players {
            let made = match player.character.index {
                knife::CODY => effects::knife(player),
                intro::MIKA => effects::ribbon(player),
                _ => continue,
            };
            player.made.extend(made);
        }
        let worn = [Worn::new(&players[0]), Worn::new(&players[1]), None];
        let players = Players::from(players);
        Ok(Self {
            knife: Knife::new(&players),
            accessories: Default::default(),
            worn,
            players,
            friend: Controls::default(),
            view: View::default(),
            random: Random::default(),
            hides_signs: false,
            shots: Shots::default(),
            effects: Effects::default(),
            flash: 0,
            round: Round::default(),
            others_take: 0,
            shakes: None,
            shakes_more: 0,
            white: White::default(),
            signs: Signs::default(),
            has_first: false,
            hud: Hud::default(),
            tally: None,
            rest: None,
            are_called: false,
            waits_for: None,
            is_told: false,
            held: [0; 2],
            sounds: Vec::new(),
        })
    }

    /// Somebody else comes with the opponent of who is alone, who starts nearer.
    pub fn join(
        &mut self,
        program: &Memory,
        alone: usize,
        character: Character,
    ) -> Result<(), DataError> {
        const NEAR: i32 = 0x40 << 16;
        const LEVEL: u8 = 0x18;
        let with = 1 - alone;
        let [near, far] = if with == 1 { [NEAR, START] } else { [-NEAR, -START] };
        let mut third = Player::new(program, character, MIDDLE + far, with == 0)?;
        (third.side, third.number, third.team) = (2, 2, with as u8);
        third.way = Way::None;
        self.players[with].x = MIDDLE + near;
        self.worn[2] = Worn::new(&third);
        self.players.join(alone, third);
        self.knife = Knife::new(&self.players);
        self.players.all_mut().for_each(|one| one.is_of_three = true);
        self.players[alone].level = LEVEL;
        // Who plays first has a table of their own.
        self.players.share_reach(|number| number != 0 || alone != 0);
        Ok(())
    }

    /// Somebody else goes with who plays, against one. The second one of them starts nearer.
    pub fn join_friend(
        &mut self,
        program: &Memory,
        alone: usize,
        character: Character,
    ) -> Result<(), DataError> {
        const NEAR: i32 = 0x4A << 16;
        const LEVEL: u8 = 8;
        self.join(program, alone, character)?;
        let with = 1 - alone;
        let [first, second] = if with == 0 { [0, 2] } else { [2, 1] };
        let sign = if with == 0 { -1 } else { 1 };
        self.players[first].x = MIDDLE + sign * START;
        self.players[second].x = MIDDLE + sign * NEAR;
        for (number, place) in [first, second, alone].into_iter().enumerate() {
            self.players[place].number = number as u8;
            self.players[place].level = LEVEL;
        }
        self.players.are_friends = true;
        self.players.share_reach(|number| number != 0);
        self.players[alone].whole = Whole::More;
        self.players[2].whole = Whole::Nobody;
        Ok(())
    }

    /// Everybody comes one after another against who plays alone, with a round for each one.
    pub fn survive(&mut self, beaten: u8, alone: usize, health: i16) {
        self.round.survived = Some(beaten);
        self.players[alone].health = health;
        self.players[1 - alone].whole = Whole::More;
    }

    /// Where they fight. *Vega* climbs the cage of his own one, and *Dhalsim* is not alone in his, but for the last fights of a story.
    pub fn come_to(&mut self, stage: u8, is_last: bool) {
        const DHALSIM: u8 = 15;
        const CAGE: u8 = 28;
        self.players.all_mut().for_each(|one| one.has_cage = stage == CAGE);
        const HIS: u8 = 15;
        if stage != HIS || is_last {
            return;
        }
        for player in self.players.all_mut().filter(|one| one.character.index == DHALSIM) {
            let friend = effects::looks_at(player);
            player.made.push(friend);
        }
    }

    /// Starts a round. Before the first one, they come in.
    pub fn open(&mut self, program: &Memory, round: u8) -> Result<(), DataError> {
        self.round.phase = Phase::Opening;
        self.round.number = round;
        // Nobody comes in when there are two friends (`0x27C34`).
        if round != 0 || self.players.are_friends {
            return self.signs.say(program, Says::Round(round));
        }
        self.waits_for = Some(round);
        self.players.all_mut().try_for_each(|one| one.wait_to_come(program))
    }

    /// They are going to talk before the first round, which does not start until [`end_talk`](Self::end_talk).
    pub fn wait_to_talk(&mut self, program: &Memory) -> Result<(), DataError> {
        let alone = self.players.alone();
        let others = [0, 1, 2].map(|number| {
            let other = if number == alone { 1 - alone } else { alone };
            self.players[other].character.index
        });
        self.players
            .all_mut()
            .zip(others)
            .try_for_each(|(one, other)| one.wait_to_talk(program, other))
    }

    /// Both of them are where they talk.
    pub fn can_talk(&self) -> bool {
        self.players.all().all(Player::has_come)
    }

    /// They have ended, and the round starts.
    pub fn end_talk(&mut self) {
        self.players.all_mut().for_each(|one| one.will_talk = false);
    }

    /// The players are still coming in, or have just done it.
    pub fn is_coming_in(&self) -> bool {
        self.waits_for.is_some()
    }

    /// Goes on for a step (`0x276E2`). The game has more than one of them in some of the pictures.
    pub fn step(&mut self, program: &Memory, controls: [Controls; 2]) -> Result<(), DataError> {
        self.step_with(program, controls, None)
    }

    /// The same in a stage, which moves with the fight and takes some of its random numbers.
    pub fn step_in(
        &mut self,
        program: &Memory,
        controls: [Controls; 2],
        stage: &mut Stage,
        turn: Turn,
    ) -> Result<(), DataError> {
        self.step_with(program, controls, Some((stage, turn)))
    }

    fn step_with(
        &mut self,
        program: &Memory,
        controls: [Controls; 2],
        mut place: Option<(&mut Stage, Turn)>,
    ) -> Result<(), DataError> {
        self.players.all_mut().for_each(Player::see_whether_has_come);
        self.shakes = None;
        self.white.start(self.view.all_pictures);
        self.follow_round(program, controls)?;
        let is_still = self.round.is_still;
        let picture = self.view.all_pictures;
        let persons = self.players.all().filter(|one| !one.is_alone()).count();
        let is_duo = self.players.are_friends && persons == 2;
        self.players.all_mut().for_each(|one| one.is_unscored = is_duo);
        self.signs.news.points = [0; 2];
        self.signs.news.is_safe = self.round.is_safe();
        self.signs.news.is_covered = self.cover().is_some();
        self.signs.step(program, &mut self.random, picture, is_still, &mut self.sounds)?;
        // The round starts after this one (`0x9B26`).
        self.white.is_new |= self.round.phase == Phase::Opening && self.signs.cue == Cue::Last;
        for (player, told) in self.players.all_mut().zip(self.signs.news.points) {
            player.earn(told);
        }
        self.flash();
        if !is_still {
            self.move_players(program, controls)?;
            self.collect_shakes();
            self.collect_whites();
            self.collect_calls();
            self.collect_points(program)?;
        }
        sound::collect(program, &mut self.players, &self.view, &mut self.sounds)?;
        if self.round.phase != Phase::Opening {
            self.view.follow(&self.players);
        }
        if let Some((stage, turn)) = &mut place {
            if let Some(shakes) = self.shakes {
                stage.shake = shakes;
            }
            let around = self.around(*turn);
            stage.move_layers(program, &around, &mut self.random)?;
            if let Some(sound) = stage.sound.take() {
                self.sounds.push(sound::from_middle(sound));
            }
        }
        let is_frozen = self.is_frozen();
        let stops = is_frozen || is_still;
        self.shots.step(program, &mut self.players, &self.view, &mut self.random, stops)?;
        if let Some(knife) = &mut self.knife
            && !stops
        {
            knife.step(program, &mut self.players, &self.view)?;
        }
        let [first, second] = &mut *self.players;
        moves::move_rope(first, second, &self.view);
        moves::move_rope(second, first, &self.view);
        self.push(program)?;
        self.shots.bounce(&self.players, stops);
        for (player, worn) in self.players.all_mut().zip(&mut self.worn) {
            if let Some(worn) = worn {
                worn.fall(program, player, is_still, is_frozen, &mut self.random, &self.effects)?;
            }
        }
        self.collect_effects();
        let worn = self.worn.each_ref().map(Option::as_ref);
        let around = effects::Around {
            players: &self.players,
            view: &self.view,
            trails: self.shots.trails(),
            shots: &self.shots,
            is_still,
            is_frozen,
            is_finishing: self.round.finish.is_some(),
            knife: self.knife.as_ref(),
            loose: worn.map(|one| one.map_or([None; 2], Worn::loose)),
            has_metal: worn.map(|one| one.is_some_and(Worn::has_claw)),
        };
        let mut said = Vec::new();
        self.effects.step(program, &around, &mut self.random, &mut said)?;
        self.shakes_more = core::mem::take(&mut self.effects.shakes);
        self.white.stays = self.effects.is_white;
        if let Some((stage, _)) = &mut place {
            stage.shake = stage.shake.wrapping_add(self.shakes_more);
        }
        for (player, told) in self.players.all_mut().zip(&mut self.effects.told) {
            player.hear(core::mem::take(told));
        }
        sound::ask(program, said, &self.view, &mut self.sounds)?;
        for (player, worn) in self.players.all_mut().zip(&mut self.worn) {
            if let Some(worn) = worn
                && !stops
            {
                worn.step(program, player, &self.view, &mut self.random)?;
            }
        }
        for (index, wears) in self.accessories.iter_mut().enumerate() {
            if index == self.players.count() {
                break;
            }
            let [player, other] =
                [index, self.players.other_of(index)].map(|one| &self.players[one]);
            wears.step(program, player, other.doing.is_freezing)?;
        }
        self.players.all_mut().for_each(Player::swing_in);
        self.step_hud(program)?;
        self.view.steps = self.view.steps.wrapping_add(1);
        self.random.skip(core::mem::take(&mut self.others_take));
        if let Some((stage, turn)) = &mut place {
            let around = self.around(*turn);
            stage.move_things(program, &around, &mut self.random)?;
        }
        if !stops && !self.round.is_safe() && self.round.phase != Phase::Opening {
            self.hit(program)?;
            self.round.follow_beaten(&mut self.players);
            self.players.share_meter();
            self.collect_effects();
        }
        sound::collect(program, &mut self.players, &self.view, &mut self.sounds)?;
        self.players.share_victory();
        for player in self.players.all_mut() {
            if let Some(kind) = player.finish.take()
                && self.round.finish.is_none()
            {
                self.round.finish = Some(Finish::new(kind));
                let option = effects::option_of(program, player.victory)?;
                self.effects.add(effects::burst(kind, player.looks_right, option));
                self.flash = 0;
                self.sounds.extend([sound::orders::STOP_MUSIC, sound::orders::FINISH]);
            }
        }
        Ok(())
    }

    /// The last one who makes the picture shake says for how long.
    fn collect_shakes(&mut self) {
        let shakes = self.players.all_mut().map(|player| core::mem::take(&mut player.shakes));
        // All of them are taken, and the last one is the one that counts.
        self.shakes = shakes.fold(None, |last, one| if one == 0 { last } else { Some(one) });
    }

    fn collect_whites(&mut self) {
        for player in self.players.all_mut() {
            self.white.is_new |= core::mem::take(&mut player.whitens);
        }
    }

    /// What the signs have to say of what the players have done (`0x2E8E0`).
    fn collect_calls(&mut self) {
        for number in 0..self.players.count() {
            let side = self.players.side_of(number);
            let player = &mut self.players[number];
            let [own, mut other] = core::mem::take(&mut player.calls);
            if core::mem::take(&mut player.can_be_first) && !self.has_first {
                self.has_first = true;
                other = Some(Call::First);
            }
            for (whose, call) in [(side, own), (1 - side, other)] {
                self.signs.news.calls[whose] = call.or(self.signs.news.calls[whose]);
            }
        }
        const MOST: u8 = 0x63;
        let players = &self.players;
        let theirs = players.foes().map(|foe| players[foe].combo).sum::<u8>().min(MOST);
        self.signs.news.counts = [theirs; 2];
        self.signs.news.counts[1 - players.alone()] = players[players.alone()].combo;
    }

    /// The points of the combos that have ended.
    fn collect_points(&mut self, program: &Memory) -> Result<(), DataError> {
        for side in 0..2 {
            let combo = self.signs.news.counts[side];
            let longest = &mut self.players[side].longest_combo;
            *longest = combo.max(*longest);
            let is_foe =
                |one: &usize| (side == self.players.alone()) == (*one != self.players.alone());
            for other in (0..self.players.count()).filter(is_foe).collect::<Vec<_>>() {
                let blows = core::mem::take(&mut self.players[other].ended_combo);
                // Of two friends, the one that they look at has them.
                let is_foe = self.players.are_friends && other == self.players.alone();
                let whose = if is_foe { self.players.target } else { side };
                self.players[whose].earn(score::of_combo(program, blows)?);
            }
        }
        Ok(())
    }

    /// The bars see how the players are before the blows of this step.
    fn step_hud(&mut self, program: &Memory) -> Result<(), DataError> {
        for player in self.players.all_mut() {
            if core::mem::take(&mut player.has_posed) {
                self.round.mark(player.team.into(), player.victory);
            }
        }
        let shown = self.shown();
        let breaking = |one: &Player| u8::from(one.breaks_guard) << one.team;
        let around = hud::Around {
            steps: self.view.steps,
            pictures: self.view.pictures,
            time: self.round.time,
            breaking: if self.flash == 0 {
                0
            } else {
                self.players.all().map(breaking).fold(0, |all, one| all | one)
            },
        };
        self.hud.step(program, &shown, around)?;
        self.players.all_mut().for_each(|one| one.has_paid = false);
        Ok(())
    }

    /// Somebody plays there against the computer. If there are two persons, nobody counts their points.
    fn is_scored(&self, side: usize) -> bool {
        let player = &self.players[side];
        self.players[1 - side].is_alone() && !player.is_alone() && !player.is_unscored
    }

    /// What the bars see of each player now.
    pub fn shown(&self) -> [Shown; 2] {
        let third = self.players.third.as_deref();
        [0, 1].map(|side| {
            let player = &self.players[side];
            let partner = third.filter(|one| usize::from(one.team) == side);
            // They share the meter, which shows the super combo of either of them.
            let freezing = partner
                .filter(|one| one.doing.is_freezing && !player.doing.is_freezing)
                .unwrap_or(player);
            let is_scored = self.is_scored(side);
            Shown {
                character: player.character,
                health: player.health,
                partner: partner.map(|one| {
                    if self.players.are_friends {
                        Partner::Friend {
                            character: one.character,
                            health: one.health,
                            is_first: one.number == 0,
                        }
                    } else {
                        Partner::Twin(one.health)
                    }
                }),
                is_outnumbered: self.players.are_friends && side == self.players.alone(),
                meter: player.meter,
                is_free: player.shadows.is_some(),
                has_whole_meter: player.has_whole_meter(),
                is_freezing: freezing.doing.is_freezing,
                strength: freezing.last_strength,
                // They have no bar for it when there are three.
                guard: if third.is_some() {
                    [0; 2]
                } else {
                    [player.guard.size, player.guard.used]
                },
                guard_before: player.guard_before,
                has_broken: player.has_paid,
                is_lying: player.harm.is_lying && third.is_none(),
                marks: self.round.marks[side],
                streak: self.round.streaks[side],
                survived: self.round.survived.filter(|_| is_scored),
                score: is_scored.then_some(player.score),
            }
        })
    }

    /// The new effects of the players.
    fn collect_effects(&mut self) {
        for made in self.players.all_mut().map(|one| &mut one.made).rev() {
            self.effects.extend(made);
        }
    }

    /// The stage goes on alone, before the fight or after it.
    pub(super) fn rest_in(
        &mut self,
        program: &Memory,
        stage: &mut Stage,
        is_frozen: bool,
    ) -> Result<(), DataError> {
        let around = self.around(Turn::Only);
        stage.move_things(program, &Around { is_frozen, ..around }, &mut self.random)
    }

    /// What the stage has to know.
    fn around(&self, turn: Turn) -> Around {
        let round = &self.round;
        Around {
            view: self.view,
            players: self.players.each_ref().map(Player::column),
            is_frozen: self.is_frozen(),
            is_extra: turn == Turn::Extra,
            is_unseen: turn == Turn::Unseen,
            is_hidden: false,
            ending: match round.phase {
                Phase::Opening | Phase::Fight => Ending::None,
                _ if round.slow[0] != 0 => Ending::Slow,
                _ => Ending::Over,
            },
        }
    }

    /// Somebody does a super combo, and nothing else moves.
    fn is_frozen(&self) -> bool {
        self.players.all().any(|one| one.doing.is_freezing)
    }

    /// The clock goes on, and maybe somebody has won.
    fn follow_round(&mut self, program: &Memory, controls: [Controls; 2]) -> Result<(), DataError> {
        let before = self.round.phase;
        self.follow_signs(program, controls)?;
        self.move_round();
        if before == Phase::Opening && self.round.phase == Phase::Fight {
            self.signs.cue = Cue::Nothing;
            self.signs.follow_blows(program)?;
        }
        if before == Phase::Decided && self.round.phase != Phase::Decided {
            let ended = self.how_it_ended();
            self.signs.say(program, Says::End(ended))?;
            self.see_what_is_left(program)?;
            if let (Ended::Beaten { .. }, Some(Winner::Player(side))) = (ended, self.round.winner) {
                let side = usize::from(side);
                self.signs.news.victories[side] = Some(self.players[side].victory);
            }
        }
        Ok(())
    }

    /// Who has won goes on with the health that they have, and some more (`0xAB2A`).
    fn see_what_is_left(&mut self, program: &Memory) -> Result<(), DataError> {
        let Some(Winner::Player(side)) =
            self.round.winner.filter(|_| self.round.survived.is_some())
        else {
            return Ok(());
        };
        let winner = &self.players[usize::from(side)];
        if !winner.is_alone() {
            let rest = Rest::new(program, winner, &self.round, &mut self.random)?;
            self.rest = Some((rest, rest.health(winner.health)));
        }
        Ok(())
    }

    /// Their health grows while it is told, one of each two steps (`0xA2AC`).
    fn recover(&mut self, is_pressed: bool) {
        let Some(((_, health), Winner::Player(side))) = self.rest.zip(self.round.winner) else {
            return;
        };
        let winner = &mut self.players[usize::from(side)];
        if is_pressed {
            winner.health = health;
        } else if self.view.steps & 1 == 0 && winner.health < health {
            winner.health += 1;
        }
    }

    fn move_round(&mut self) {
        let is_covered = self.cover().is_some();
        let waits = is_covered || self.is_frozen();
        self.round.are_done = self.players.are_sides(|one| one.is_done);
        let was_finishing = self.round.finish.is_some();
        self.round.step(&mut self.players, self.signs.cue, is_covered, waits);
        if was_finishing && self.round.finish.is_none() {
            self.sounds.push(sound::orders::FINISH_ENDS);
        }
        let is_covered = self.cover().is_some();
        for player in self.players.all_mut() {
            player.ending = self.round.ending(player.team, is_covered);
        }
    }

    /// What the winner of a round gets if it was against the computer (`0xA1E2`).
    fn tally(&mut self, program: &Memory, side: usize) -> Result<(), DataError> {
        if self.is_scored(side) {
            let friend = self.players.third.as_deref().filter(|_| self.players.are_friends);
            let tally = Tally::new(program, &self.players[side], friend, &self.round)?;
            self.players[side].earn(tally.points());
            self.tally = Some(tally);
        }
        Ok(())
    }

    /// What the signs have to say now, and whether somebody does not want to wait for them.
    fn follow_signs(&mut self, program: &Memory, controls: [Controls; 2]) -> Result<(), DataError> {
        let held = controls.map(|one| one.buttons.0);
        let is_pressed = held.iter().zip(self.held).any(|(now, before)| now & !before != 0);
        self.held = held;
        if let Some(round) = self.waits_for {
            if !self.players.all().any(|one| one.is_coming() || one.will_talk) {
                self.waits_for = None;
                self.signs.say(program, Says::Round(round))?;
            }
            return Ok(());
        }
        match (self.round.phase, self.signs.cue) {
            (Phase::Opening, Cue::Gone) if !self.are_called && self.signs.is_empty() => {
                self.are_called = true;
                self.signs.say(program, Says::Fight)
            }
            (Phase::Tells, Cue::Told) if !self.is_told => {
                self.is_told = true;
                if let Some(Winner::Player(side)) = self.round.winner {
                    let side = usize::from(side);
                    if self.round.survived.is_none() {
                        self.tally(program, side)?;
                    }
                    let count = match (self.tally, self.rest) {
                        (Some(tally), _) => Count::Points(tally),
                        (None, Some((rest, _))) => Count::Rest(rest),
                        (None, None) => Count::Matches {
                            combo: self.players[side].longest_combo,
                            streak: self.round.streaks[side],
                        },
                    };
                    let is_last = self.round.is_last();
                    self.signs.say(program, Says::Winner { is_last, count })
                } else {
                    self.signs.cue = Cue::Done;
                    Ok(())
                }
            }
            (Phase::Tells, _) => {
                let is_whole = |(_, health)| self.players.iter().any(|one| one.health == health);
                if !self.rest.is_none_or(is_whole) {
                    self.recover(is_pressed);
                } else if is_pressed {
                    self.signs.hurry();
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn how_it_ended(&self) -> Ended {
        let is_draw = self.round.winner == Some(Winner::Nobody);
        // It is not told if there were three, but for two friends if both are whole.
        let can_be_perfect = [self.players.third.is_none() || self.players.are_friends, true];
        let are_whole = self.players.are_sides(|one| one.health == HEALTH);
        let is_perfect = (0..2).any(|side| {
            let is_whole = if self.players.are_friends {
                are_whole[side]
            } else {
                self.players[side].health == HEALTH
            };
            self.round.winner == Some(Winner::Player(side as u8))
                && is_whole
                && can_be_perfect[side]
        });
        match (self.round.is_time_over, is_draw) {
            (true, _) => Ended::Time { is_draw, is_perfect },
            (false, true) => Ended::Both,
            (false, false) => Ended::Beaten { is_perfect },
        }
    }

    /// The round when the next step starts. In some of them the players do not move, as after the last blow.
    pub fn next_round(&self) -> Round {
        let mut next = self.clone();
        next.move_round();
        next.round
    }

    fn move_players(&mut self, program: &Memory, controls: [Controls; 2]) -> Result<(), DataError> {
        self.players.choose_target();
        self.face();
        let controls = [controls[0], controls[1], self.friend];
        for (player, controls) in self.players.all_mut().zip(controls) {
            player.read(controls);
            player.is_waiting = self.round.phase == Phase::Opening;
            player.see_time(self.round.time);
        }
        for index in self.random.order(program, &self.players)?.into_iter().flatten() {
            // With a super combo, only who does it moves for a while.
            if self.is_frozen() && !self.players[index].doing.is_freezing {
                continue;
            }
            // Who holds the other one goes for both, and once more when it has just started.
            if self.players[index].hold.link == Link::IsHeld {
                continue;
            }
            let was_holding = self.players[index].hold.link == Link::Holds;
            self.step_one(program, controls, index)?;
            if self.players[index].hold.link == Link::Holds {
                if !was_holding {
                    self.step_one(program, controls, index)?;
                }
                let other = self.players.other_of(index);
                self.step_one(program, controls, other)?;
            }
        }
        self.measure(program)?;
        self.forget_hits();
        Ok(())
    }

    /// The stage is hidden for a while when a guard breaks (`0xB718`).
    fn flash(&mut self) {
        const STEPS: u8 = 16;
        if self.flash != 0 {
            self.flash -= 1;
            if self.flash == 0 {
                for player in self.players.all_mut() {
                    player.breaks_guard = false;
                }
            }
        } else if self.cover().is_none() && self.players.all().any(|one| one.breaks_guard) {
            self.flash = STEPS - 1;
        }
    }

    /// The bars are not seen while something hides the stage, unless it is a guard that breaks (`0x2187C`).
    pub fn shows_hud(&self) -> bool {
        !self.hides_signs && (self.cover().is_none() || self.flash != 0)
    }

    /// What hides the stage, if anything.
    pub fn cover(&self) -> Option<Cover> {
        const BLUE: Cover = Cover::Color(0xF00F);
        let by_players = self.players.all().find_map(|one| one.covers);
        let by_round = self.round.finish.map(|finish| Cover::Burst(finish.kind));
        by_players.map(Cover::Color).or(by_round).or((self.flash != 0).then_some(BLUE))
    }

    fn step_one(
        &mut self,
        program: &Memory,
        controls: [Controls; 3],
        index: usize,
    ) -> Result<(), DataError> {
        let second = match self.players.second() {
            _ if self.players.third.is_none() => None,
            Some(second) if second == index => None,
            Some(second) => Some(self.players[second].threat(program)?),
            None => Some(Threat::default()),
        };
        self.players[index].second = second;
        self.players.tell_company();
        // The other two know each other, who may do something together.
        self.players.meet_partner(index);
        let done = self.step_alone(program, controls, index);
        self.players.leave_partner(index);
        done?;
        self.players.stagger(index);
        self.players.look_at_holder(index);
        self.players.share_meter();
        Ok(())
    }

    fn step_alone(
        &mut self,
        program: &Memory,
        controls: [Controls; 3],
        index: usize,
    ) -> Result<(), DataError> {
        let [player, other] = self.players.couple(index);
        let is_hurt = player.action == Action::Hurt(Hurt::Start);
        player.step(
            program,
            controls[index].stick,
            other,
            &self.view,
            &mut self.random,
            &mut self.shots,
        )?;
        let partner = player.partner.as_deref_mut().map(|one| &mut one.made);
        for made in [&mut player.made, &mut other.made].into_iter().chain(partner) {
            self.effects.extend(made);
        }
        if player.has_reset {
            other.escape();
        }
        // Also who starts to be hurt, when both have hit each other (`0x2BCD8`).
        if player.has_reset || player.has_landed || is_hurt {
            other.harm.cannot_recover = false;
        }
        if core::mem::take(&mut player.pushes) {
            const STEPS: u8 = 0x1F;
            other.pushed = STEPS;
        }
        let back = core::mem::take(&mut player.sent_back);
        let bounces = other.doing.is_bouncing;
        if !other.is_in_air || bounces {
            other.x += i32::from(back) << 16;
        }
        if is_hurt {
            self.players.keeps_target = 0;
        }
        Ok(())
    }

    /// An attack that has ended can hit again (`0x27884`).
    fn forget_hits(&mut self) {
        for foe in self.players.foes() {
            self.players.swap_for(foe);
            let [first, second] = self.players.lone_first();
            let is_hitting = [&*first, &*second].map(|one| one.animation.frame.attack != 0);
            for (player, is_hit) in [second, first].into_iter().zip(is_hitting) {
                if !is_hit {
                    player.last_hit = 0;
                }
            }
            self.players.swap_for(foe);
        }
    }

    /// Each one wants to look at the other, unless they are too near (`0x279CA`).
    fn face(&mut self) {
        const NEAR: i16 = 0x18;
        for index in 0..self.players.count() {
            let [player, other] = self.players.couple(index);
            // It is not the same at both sides.
            let distance = player.column().wrapping_sub(other.column());
            if !(-NEAR..=NEAR).contains(&distance) {
                player.wants_right = distance < 0;
            }
        }
    }

    /// How far each one is from the box of the other that pushes (`0x278FA`).
    fn measure(&mut self, program: &Memory) -> Result<(), DataError> {
        for index in 0..self.players.count() {
            let [player, other] = self.players.couple(index);
            let boxes = other.boxes(program)?;
            let other = other.column();
            // Without one, it is to their middle.
            let start = boxes.push.map_or(0, |area| area.x.wrapping_sub(area.width as i16));
            let start = if player.wants_right { start } else { start.wrapping_neg() };
            player.distance =
                player.column().wrapping_sub(start.wrapping_add(other)).wrapping_abs();
        }
        Ok(())
    }

    /// Who is over the other's place pushes them (`0x249CC`).
    fn push(&mut self, program: &Memory) -> Result<(), DataError> {
        if self.players.third.is_none() && core::mem::take(&mut self.players[0].stays) {
            let [first, second] = self.players.each_mut();
            return Self::push_two(program, [second, first]);
        }
        let are_friends = self.players.are_friends;
        for foe in self.players.foes() {
            let [first, second] = self.players.with(foe);
            // Who goes with a friend is the first one.
            Self::push_two(program, if are_friends { [second, first] } else { [first, second] })?;
        }
        Ok(())
    }

    fn push_two(program: &Memory, [first, second]: [&mut Player; 2]) -> Result<(), DataError> {
        // Of two foes, only the last one counts for who is alone.
        [first.touches, second.touches] = [false; 2];
        if [&*first, &*second].iter().any(|one| one.hold.link != Link::None || one.is_beaten()) {
            return Ok(());
        }
        let (Some(a), Some(b)) = (first.boxes(program)?.push, second.boxes(program)?.push) else {
            return Ok(());
        };
        let [[ax, ay], [bx, by]] = [first.center(&a), second.center(&b)];
        if by.wrapping_sub(ay).wrapping_abs() >= (a.height + b.height) as i16 {
            return Ok(());
        }
        let is_after = bx < ax;
        let over = (a.width + b.width) as i16 - bx.wrapping_sub(ax).wrapping_abs();
        if over < 0 {
            return Ok(());
        }
        [first.touches, second.touches] = [true; 2];
        if first.goes_through || second.goes_through {
            return Ok(());
        }
        let over = i32::from(over) << 16;
        // Who is at an edge, or in the air, stays there, and the other one goes away.
        let moves_first = match (first.edge, second.edge) {
            (None, None) => match (first.counts_as_in_air(), second.counts_as_in_air()) {
                (true, false) => Some(true),
                (false, true) => Some(false),
                _ => None,
            },
            (Some(_), None) => Some(false),
            (Some(_), Some(_)) if !first.counts_as_in_air() && second.counts_as_in_air() => {
                Some(false)
            }
            _ => Some(true),
        };
        match moves_first {
            None => {
                let mut away = over / 2;
                if is_after && first.column() >= second.column() {
                    away = -away;
                }
                first.x -= away;
                second.x += away;
            }
            Some(is_first) => {
                let [moved, other] = if is_first { [first, second] } else { [second, first] };
                let is_right = match other.edge {
                    Some(edge) => edge == Edge::Left,
                    None => is_after == is_first,
                };
                moved.x += if is_right { over } else { -over };
            }
        }
        Ok(())
    }
}

/// An edge of what is seen, which nobody can go through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// The left one.
    Left,
    /// The right one.
    Right,
}

/// The random numbers of the game (`0x1BDA6`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Random(pub u16);

impl Random {
    /// After giving some numbers since a state that takes the longest to come back, which is two of every three of all that
    /// there are. From a few others it gives the same one for ever, and then the computer may never find what to do. The
    /// original does not come to them, as it goes on from where it was when it was turned off (`0x2C48`).
    pub fn after(numbers: u16) -> Self {
        const LONGEST: Random = Random(0x56);
        let mut random = LONGEST;
        (0..numbers).for_each(|_| _ = random.roll());
        random
    }

    /// The next one.
    pub fn roll(&mut self) -> u8 {
        let [_, low] = self.0.to_be_bytes();
        let [more, _] = self.0.wrapping_mul(3).to_be_bytes();
        let sum = low.wrapping_add(more);
        self.0 = u16::from_be_bytes([more, sum]);
        sum
    }

    /// Those that decide something that is not done here, such as the place of some dust.
    fn skip(&mut self, times: u8) {
        for _ in 0..times {
            self.roll();
        }
    }

    /// In which order the players go (`0x277EE`).
    fn order(
        &mut self,
        program: &Memory,
        players: &Players,
    ) -> Result<[Option<usize>; 4], DataError> {
        // Each entry has an order for four players. The second and the third of those are never there at once.
        const OF_TWO: [Option<usize>; 4] = [Some(0), Some(1), None, None];
        const OF_THREE: [[Option<usize>; 4]; 2] =
            [[Some(0), None, Some(1), Some(2)], [None, Some(1), Some(0), Some(2)]];
        const ORDERS: u32 = Memory::encrypted(0x2_7804);
        let address = ORDERS + u32::from(self.roll() & 0x3C);
        let all: [u8; 4] = program.bytes(address).ok_or(DataError { address })?;
        const OF_FRIENDS: [[Option<usize>; 4]; 2] =
            [[Some(2), Some(1), Some(0), None], [Some(0), Some(2), Some(1), None]];
        let players = match players.count() {
            2 => OF_TWO,
            _ if players.are_friends => OF_FRIENDS[players.alone()],
            _ => OF_THREE[players.alone()],
        };
        Ok(all.map(|one| players.get(usize::from(one)).copied().flatten()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alpha::{
        character::{List, Style},
        hud::won,
    };
    use alloc::{vec, vec::Vec};

    /// Where the animations of the effects are, and as much of the program as that takes.
    const EFFECTS: usize = 0x2E_50A0;
    /// The lists of the big texts.
    const SIGNS: [usize; 3] = [0x7_CDD2, 0x7_E0E6, 0x2F_3B20];
    /// The bars have their colors after all that.
    const SIZE: usize = 0x36_0000;

    fn bytes(program: &Memory) -> Vec<u8> {
        (0..SIZE as u32).map(|at| program.u8(at).unwrap()).collect()
    }

    /// A program with some characters, whose animations are all a picture of three steps, with a box to push.
    pub(super) fn program() -> Memory {
        const LISTS: usize = 0x100;
        const LIST: usize = 0x200;
        const FRAME: usize = 0x300;
        const FRAME_BOXES: usize = 0x400;
        const BOXES: usize = 0x500;
        let mut data: Vec<u8> = vec![0; SIZE];
        let mut put = |at: usize, bytes: &[u8]| data[at..at + bytes.len()].copy_from_slice(bytes);
        for i in 0..4 {
            put(0xD_D412 + 4 * i, &(LISTS as u32).to_be_bytes());
            put(0xD_D092 + 4 * i, &(FRAME_BOXES as u32).to_be_bytes());
            put(0xD_D012 + 4 * i, &(BOXES as u32).to_be_bytes());
        }
        for i in 0..12 {
            put(LISTS + 4 * i, &(LIST as u32).to_be_bytes());
        }
        for i in 0..0x40 {
            put(LIST + 2 * i, &((FRAME - LIST) as u16).to_be_bytes());
        }
        put(FRAME, &[3, 0x40]);
        put(FRAME_BOXES + 3, &[1]);
        put(BOXES, &(BOXES as u32 + 0x10).to_be_bytes());
        // The first one of a list is never used. Center, and half of the size.
        put(BOXES + 0x10 + 0x10, &[0, 0, 0, 0x28, 0, 0x14, 0, 0x28]);
        put(BOXES + 0x10 + 6, &[0, 8]);
        put(0xD_CAD2, &[0, 24]);
        put(0xD_D492, &(-0x3_0000_i32).to_be_bytes());
        put(0xD_D496, &0x2_0000_i32.to_be_bytes());
        for (at, x) in [(0xD_D792, 0), (0xD_D7B2, -0x3_8000_i32), (0xD_D7C2, 0x4_0000)] {
            put(at, &x.to_be_bytes());
            put(at + 4, &0x7_2000_i32.to_be_bytes());
            put(at + 12, &(-0x5000_i32).to_be_bytes());
        }
        // All the effects have the same picture, which ends at once.
        for i in 0..0x100 {
            put(EFFECTS + 2 * i, &[2, 0]);
        }
        put(EFFECTS + 0x200, &[1, 0x80, 0, 0, 0, 0, 0, 0]);
        put(EFFECTS + 0x208, &(EFFECTS as u32 + 0x200).to_be_bytes());
        // And so are those of the texts.
        for list in SIGNS {
            for i in 0..0x20 {
                put(list + 2 * i, &[0, 0x40]);
            }
            put(list + 0x40, &[1, 0x80]);
            put(list + 0x48, &(list as u32 + 0x40).to_be_bytes());
        }
        // Only the players 0 and 1 matter in the orders.
        for i in 0..16 {
            put(0x2_7804 + 4 * i, &[2, (i % 2) as u8, 3, 1 - (i % 2) as u8]);
        }
        Memory::plain(data)
    }

    pub(super) fn start(program: &Memory) -> Fight {
        Fight::new(program, [Character { index: 0, style: Style::A, is_bare: false }; 2]).unwrap()
    }

    const RIGHT: Stick = Stick { right: true, left: false, down: false, up: false };
    const LEFT: Stick = Stick { right: false, left: true, ..RIGHT };
    const NONE: Stick = Stick { right: false, ..RIGHT };

    fn sticks(all: [Stick; 2]) -> [Controls; 2] {
        all.map(|stick| Controls { stick, ..Controls::default() })
    }

    fn columns(fight: &Fight) -> [i16; 2] {
        [fight.players[0].column(), fight.players[1].column()]
    }

    #[test]
    fn a_dodge_is_that_of_how_they_are_and_not_of_the_guard() {
        for is_low in [false, true] {
            let program = program();
            let mut fight = start(&program);
            fight.step(&program, sticks([NONE, NONE])).unwrap();
            fight.players[1].is_low = is_low;
            fight.players[1].action = Action::Dodge { is_low: !is_low, is_going: false };
            fight.step(&program, sticks([NONE, NONE])).unwrap();
            assert_eq!(fight.players[1].action, Action::Dodge { is_low, is_going: true });
        }
    }

    #[test]
    fn stars_go_around_who_is_dizzy_until_they_are_not() {
        let program = program();
        let mut fight = start(&program);
        let stars = |fight: &Fight| fight.effects.taken().iter().filter(|one| **one).count();
        fight.players[1].stun.is_dizzy = true;
        fight.players[1].see_stars(&mut fight.random);
        for _ in 0..0x50 {
            fight.step(&program, sticks([NONE, NONE])).unwrap();
        }
        assert_eq!(stars(&fight), 3);
        fight.players[1].stun.is_dizzy = false;
        fight.step(&program, sticks([NONE, NONE])).unwrap();
        assert_eq!(stars(&fight), 3, "their places are free a step later");
        fight.step(&program, sticks([NONE, NONE])).unwrap();
        assert_eq!(stars(&fight), 0);
    }

    #[test]
    fn nobody_who_is_beaten_sees_stars() {
        let program = program();
        let mut fight = start(&program);
        fight.players[0].health = -1;
        fight.players[0].see_stars(&mut fight.random);
        assert!(fight.players[0].made.is_empty() && fight.players[0].said.is_empty());
    }

    /// The same as the usual one, and the frame that all of them show has a voice.
    fn program_with_voice(sound: u16, bare: u16) -> Memory {
        const LIST: usize = 0x900;
        const FRAME_ACTIONS: usize = 0xD_D112;
        const VOICES: usize = 0xD_F812;
        const BARE: usize = 0x14_1764;
        let mut data = bytes(&program());
        let mut put = |at: usize, bytes: &[u8]| data[at..at + bytes.len()].copy_from_slice(bytes);
        for i in [0, 2, 28] {
            put(FRAME_ACTIONS + 4 * i, &(LIST as u32).to_be_bytes());
            put(VOICES + 4 * i, &(LIST as u32 + 0x10).to_be_bytes());
        }
        put(LIST + 2, &[1]);
        put(LIST + 0x18, &sound.to_be_bytes());
        put(BARE + 8, &bare.to_be_bytes());
        Memory::plain(data)
    }

    fn heard(player: &mut Player) -> Vec<(u16, i16)> {
        core::mem::take(&mut player.said).iter().map(|one| (one.sound, one.x)).collect()
    }

    #[test]
    fn a_frame_is_heard_at_once_and_where_they_are() {
        const SOUND: u16 = 0x224;
        let program = program_with_voice(SOUND, 0);
        let mut fight = start(&program);
        let player = &mut fight.players[0];
        player.say_frame(&program).unwrap();
        heard(player);
        let column = player.column();
        player.show(&program, 0).unwrap();
        player.x += 0x40 << 16;
        player.show(&program, 1).unwrap();
        // The first one is never seen, and the second one is not said again at the end of the step.
        player.say_frame(&program).unwrap();
        assert_eq!(heard(player), [(SOUND, column), (SOUND, column + 0x40)]);
    }

    #[test]
    fn vega_sounds_like_the_others_without_his_claw() {
        let program = program_with_voice(0x224, 0x220);
        let mut fight = start(&program);
        let player = &mut fight.players[0];
        player.character.index = worn::VEGA;
        let mut voice = |is_bare: bool| {
            player.character.is_bare = is_bare;
            player.character.voice(&program, 1).unwrap()
        };
        assert_eq!([voice(false), voice(true)], [Some(0x224), Some(0x220)]);
    }

    #[test]
    fn the_images_of_who_slides_end_with_the_move() {
        let program = program();
        let mut fight = start(&program);
        let special = Special { id: 0x10, is_super: false };
        let seen = |fight: &Fight| fight.effects.count();
        let slides = effects::slides(&fight.players[0]);
        fight.players[0].made.extend(slides);
        fight.players[0].action = Action::Special { special, part: 0 };
        fight.collect_effects();
        assert_eq!(seen(&fight), 3);
        fight.players[0].action = Action::Stand;
        for _ in 0..0x14 {
            fight.step(&program, sticks([NONE; 2])).unwrap();
        }
        assert_eq!(seen(&fight), 0);
    }

    #[test]
    fn the_lights_of_akuma_in_the_air_are_not_more_when_it_is_stronger() {
        const AKUMA: u8 = 2;
        const IN_AIR: u8 = 0x12;
        const ON_FLOOR: u8 = 0x16;
        let program = program();
        let mut fight = start(&program);
        let player = &mut fight.players[0];
        player.character.index = AKUMA;
        player.last_strength = 4;
        let lights = |id: u8| effects::flash(&program, player, id).unwrap().len();
        assert_eq!([IN_AIR, ON_FLOOR].map(lights), [1, 3]);
        // They come in two places.
        let places = [false, true].map(|is_further| {
            let lights = effects::flash_in_air(&program, player, is_further).unwrap();
            assert_eq!(lights.len(), 1);
            alloc::format!("{lights:?}")
        });
        assert_ne!(places[0], places[1]);
    }

    #[test]
    fn the_last_super_combo_of_ryu_and_sagat_has_other_lights() {
        const SAGAT: u8 = 0xB;
        let program = program();
        let mut fight = start(&program);
        let player = &mut fight.players[0];
        let mut lights = |who: u8, id: u8, style: Style, strength: u8| {
            (player.character.index, player.character.style) = (who, style);
            player.last_strength = strength;
            effects::flash(&program, player, id).unwrap().len()
        };
        for (who, id) in [(0, 8), (SAGAT, 0xC)] {
            assert_eq!([0, 2, 4].map(|strength| lights(who, id, Style::A, strength)), [0, 2, 3]);
        }
        assert_eq!(lights(0, 8, Style::X, 4), 1);
        assert_eq!(lights(SAGAT, 0xC, Style::X, 4), 3);
        assert_eq!(lights(0, 0xA, Style::A, 0), 1, "the others have one with the weakest");
    }

    #[test]
    fn who_calls_their_shadows_shines_on_the_side_that_they_are_drawn() {
        let program = program();
        let mut fight = start(&program);
        let player = &mut fight.players[0];
        let mut shine = |looks_right: bool| {
            player.looks_right = looks_right;
            let x = effects::calls_shadows(player).next().unwrap().x;
            (x - player.x) >> 16
        };
        assert_eq!([shine(true), shine(false)], [-0x13, 0x13]);
    }

    #[test]
    fn the_help_for_who_loses_is_read_from_the_code() {
        const HELP: usize = 0x2_039C;
        const MORE: u8 = 4;
        let plain = program();
        let mut code = bytes(&plain);
        code[HELP..HELP + 0x10].fill(MORE);
        let mut data = bytes(&plain);
        data[HELP..HELP + 0x10].fill(0xEE);
        let program = Memory::with_code(data, code);
        let mut fight = start(&plain);
        fight.round.wins = [1, 0];
        fight.help_loser(&program).unwrap();
        assert_eq!(fight.players[1].level, player::PERSON_LEVEL + MORE);
    }

    #[test]
    fn who_walks_pushes_the_other() {
        let program = program();
        let mut fight = start(&program);
        assert_eq!(columns(&fight), [0x220, 0x2E0]);
        fight.step(&program, sticks([RIGHT, NONE])).unwrap();
        assert_eq!(columns(&fight), [0x220, 0x2E0], "it takes a step to start");
        for _ in 0..70 {
            fight.step(&program, sticks([RIGHT, NONE])).unwrap();
        }
        let [first, second] = columns(&fight);
        assert_eq!(second - first, 0x28);
        assert_eq!(first, 0x220 + 70 * 3 - (second - 0x2E0), "each one gives half of the way");
        // They push the other way with the same strength.
        fight.step(&program, sticks([RIGHT, LEFT])).unwrap();
        let before = columns(&fight);
        for _ in 0..5 {
            fight.step(&program, sticks([RIGHT, LEFT])).unwrap();
        }
        assert_eq!(columns(&fight), before);
    }

    /// A blow shakes the picture from the step it hits in, and only that one starts it.
    #[test]
    fn a_blow_shakes_the_picture_once() {
        let program = program();
        let mut fight = start(&program);
        fight.players[1].shakes = 0x18;
        fight.step(&program, sticks([NONE; 2])).unwrap();
        assert_eq!(fight.shakes, Some(0x18));
        fight.step(&program, sticks([NONE; 2])).unwrap();
        assert_eq!(fight.shakes, None);
    }

    #[test]
    fn the_players_can_go_as_far_as_a_wide_view_shows() {
        let program = program();
        let mut fight = start(&program);
        fight.view.is_wide = true;
        for _ in 0..200 {
            fight.step(&program, sticks([LEFT, RIGHT])).unwrap();
        }
        let shown = fight.view.wide_edges();
        assert_eq!(shown.right - shown.left, 512);
        assert_eq!(columns(&fight), [shown.left + 24, shown.right - 24]);
        let edges = fight.players.each_ref().map(|one| one.edge);
        assert_eq!(edges, [Some(Edge::Left), Some(Edge::Right)]);
        fight.view.is_wide = false;
        for _ in 0..60 {
            fight.step(&program, sticks([NONE; 2])).unwrap();
        }
        let [one, two] = columns(&fight);
        assert_eq!(two - one, View::WIDTH - 48);
    }

    #[test]
    fn nobody_leaves_the_view() {
        let program = program();
        let mut fight = start(&program);
        for _ in 0..200 {
            fight.step(&program, sticks([LEFT, RIGHT])).unwrap();
        }
        let left = fight.view.x;
        assert_eq!(columns(&fight), [left + 24, left + View::WIDTH - 24]);
        assert_eq!(
            fight.players.each_ref().map(|one| one.edge),
            [Some(Edge::Left), Some(Edge::Right)]
        );
    }

    #[test]
    fn a_jump_forward_goes_over_the_other_and_turns() {
        let program = program();
        let mut fight = start(&program);
        fight.players[0].x = fight.players[1].x - (0x40 << 16);
        let jump = Stick { up: true, ..RIGHT };
        let mut highest = 0;
        for i in 0..60 {
            fight.step(&program, sticks([if i < 5 { jump } else { NONE }, NONE])).unwrap();
            highest = highest.max(fight.players[0].row());
        }
        let [first, second] = &*fight.players;
        assert_eq!((first.y, first.is_in_air), (FLOOR, false));
        assert!(highest > 0x60, "{highest}");
        assert!(first.x > second.x);
        assert_eq!((first.looks_right, second.looks_right), (false, true));
    }

    #[test]
    fn who_is_about_to_be_hit_can_wait_for_it() {
        let program = program();
        let mut fight = start(&program);
        fight.players[1].x = fight.players[0].x + (0x40 << 16);
        let punch = Controls { buttons: Buttons(1), ..Controls::default() };
        let away = Controls { stick: RIGHT, ..Controls::default() };
        fight.step(&program, [punch, Controls::default()]).unwrap();
        let blow = Blow { is_low: false, is_kick: false, strength: 0 };
        assert_eq!(fight.players[0].action, Action::Attack { blow, part: 2, own: None });
        assert_eq!(fight.players[1].action, Action::Stand);
        fight.step(&program, [punch, away]).unwrap();
        assert_eq!(fight.players[1].action, Action::Guard { is_low: false, is_over: false });
        // The button is still held, so there is not another one.
        for _ in 0..4 {
            fight.step(&program, [punch, away]).unwrap();
        }
        assert_eq!(fight.players.each_ref().map(|one| one.action), [Action::Stand, Action::Walk]);
    }

    /// The same, and all their blows hit from the first step.
    fn program_with_blows() -> Memory {
        const LIST: usize = 0x700;
        const FRAME: usize = 0x800;
        const BOXES: usize = 0x510;
        let mut data = bytes(&program());
        let mut put = |at: usize, bytes: &[u8]| data[at..at + bytes.len()].copy_from_slice(bytes);
        put(0x100 + 4 * List::Fourth as usize, &(LIST as u32).to_be_bytes());
        for i in 0..0x40 {
            put(LIST + 2 * i, &((FRAME - LIST) as u16).to_be_bytes());
        }
        put(FRAME, &[3, 0x40, 0, 0, 0, 0, 0, 0, 1, 1]);
        // They can be hit in the body.
        put(0x300 + 8, &[1]);
        put(0x400 + 4, &[0, 1, 0, 1]);
        put(BOXES + 2, &[0, 8]);
        put(BOXES + 8, &[1, 0]);
        put(
            BOXES + 0x100 + 0x20,
            // The area, 10 points, how far, how they fall, the side, the stun, the reaction, the number, ...
            &[0, 0, 0, 0x28, 0, 0x60, 0, 0x28, 10, 0, 0, 0, 5, 0, 1, 0, 2],
        );
        for points in 0..0x80 {
            put(0xC_3B3A + 0x20 * points + 0x10, &[points as u8]);
            put(0xC_605A + points, &[points as u8]);
            put(0xC_7CDA + points, &[points as u8]);
        }
        put(0xD_F912, &[0x30]);
        put(0xD_F932, &[0x40]);
        // They slide four columns and then two.
        put(0x2_D102, &[0, 0x10]);
        put(0x2_D112, &[4, 2, 0xFF]);
        for (i, speed) in [0x1_0000, 0, 0x2_0000, -0x8000_i32].into_iter().enumerate() {
            put(0x2_C57C + 4 * i, &speed.to_be_bytes());
        }
        Memory::plain(data)
    }

    const PUNCH: Controls = Controls { stick: NONE, buttons: Buttons(1) };

    fn start_near(program: &Memory) -> Fight {
        let mut fight = start(program);
        fight.players[1].x = fight.players[0].x + (0x40 << 16);
        fight.step(program, sticks([NONE; 2])).unwrap();
        fight
    }

    #[test]
    fn a_blow_hurts_and_sends_back() {
        let program = program_with_blows();
        let mut fight = start_near(&program);
        let before = columns(&fight);
        fight.step(&program, [PUNCH, Controls::default()]).unwrap();
        let [first, second] = &*fight.players;
        assert_eq!((first.health, second.health), (HEALTH, HEALTH - 10));
        assert_eq!((first.stop, second.stop), (2, 2));
        assert_eq!(second.action, Action::Hurt(Hurt::Start));
        assert_eq!((second.stun.amount, second.combo), (5, 1));
        for _ in 0..12 {
            fight.step(&program, [PUNCH, Controls::default()]).unwrap();
        }
        let [first, second] = &*fight.players;
        assert_eq!(second.health, HEALTH - 10, "the same blow does not hit again");
        assert_eq!((first.action, second.action), (Action::Stand, Action::Stand));
        assert_eq!(second.combo, 0);
        assert_eq!(columns(&fight), [before[0], before[1] + 6]);
    }

    #[test]
    fn the_flames_end_before_who_burns_stands_again() {
        let program = program_with_blows();
        let mut fight = start_near(&program);
        fight.step(&program, [PUNCH, Controls::default()]).unwrap();
        fight.players[1].harm.is_burning = true;
        let mut was_hurt = false;
        for _ in 0..12 {
            fight.step(&program, [PUNCH, Controls::default()]).unwrap();
            if !fight.players[1].harm.is_burning {
                was_hurt = matches!(fight.players[1].action, Action::Hurt(_));
                break;
            }
        }
        assert!(was_hurt);
    }

    /// Presses a button with the stick forward, and keeps the frame that comes with this mark.
    fn start_own_blow(program: &Memory, buttons: Buttons, mark: u8) -> Fight {
        let mut fight = start(program);
        fight.step(program, sticks([NONE; 2])).unwrap();
        let press = Controls { stick: RIGHT, buttons };
        fight.step(program, [press, Controls::default()]).unwrap();
        let animation = &mut fight.players[0].animation;
        (animation.frame.mark, animation.steps) = (mark, 20);
        fight
    }

    #[test]
    fn some_go_forward_with_a_blow_of_their_own() {
        let program = program_with_blows();
        let mut fight = start_own_blow(&program, Buttons(2), 1);
        let before = columns(&fight)[0];
        for _ in 0..3 {
            fight.step(&program, sticks([NONE; 2])).unwrap();
        }
        assert_eq!(columns(&fight)[0], before + 6);
        fight.players[0].animation.frame.mark = 0;
        fight.step(&program, sticks([NONE; 2])).unwrap();
        assert_eq!(columns(&fight)[0], before + 6);
    }

    #[test]
    fn a_kick_of_their_own_can_leave_the_floor() {
        let program = program_with_blows();
        let mut fight = start_own_blow(&program, Buttons(0x20), 0);
        let part = |fight: &Fight| match fight.players[0].action {
            Action::Attack { part, .. } => part,
            _ => 0,
        };
        let before = columns(&fight)[0];
        fight.step(&program, sticks([NONE; 2])).unwrap();
        assert!(fight.players[0].is_in_air);
        assert_eq!((fight.players[0].y - FLOOR, part(&fight)), (4 << 16, 4));
        let steps = (0..40).position(|_| {
            fight.step(&program, sticks([NONE; 2])).unwrap();
            !fight.players[0].is_in_air
        });
        assert_eq!((steps, part(&fight)), (Some(21), 6));
        assert_eq!(columns(&fight)[0], before + 77);
    }

    #[test]
    fn a_blow_can_be_avoided() {
        let program = program_with_blows();
        let mut fight = start_near(&program);
        fight.players[1].character.style = Style::V;
        fight.players[1].animation.frame.guard = 5;
        fight.step(&program, [PUNCH, Controls::default()]).unwrap();
        let [first, second] = &*fight.players;
        assert_eq!((second.health, second.guard.used), (HEALTH, 0));
        assert_eq!((first.stop, first.has_hit), (0, false));
        assert_eq!(second.action, Action::Dodge { is_low: false, is_going: false });
        fight.step(&program, [PUNCH, Controls::default()]).unwrap();
        let second = &fight.players[1];
        assert_eq!(second.action, Action::Dodge { is_low: false, is_going: true });
        assert_eq!(second.dodges, 1);
    }

    /// The same, and the punches that hold take 20 points at the end.
    fn program_with_holds() -> Memory {
        const LISTS: usize = 0x1500;
        const LIST: usize = 0x1600;
        const FRAME: usize = 0x1700;
        const STRIKES: usize = 0x610;
        let mut data = bytes(&program_with_blows());
        let mut put = |at: usize, bytes: &[u8]| data[at..at + bytes.len()].copy_from_slice(bytes);
        put(STRIKES + 0x20 * 0x4D, &[0, 0, 0, 0x28, 0, 0x30, 0, 0x28, 20, 0, 0, 0, 5, 0, 1, 0, 2]);
        // The animations of who holds are always at their end.
        put(0x100 + 4 * List::Third as usize, &(LIST as u32).to_be_bytes());
        for i in 0..0x40 {
            put(LIST + 2 * i, &((FRAME - LIST) as u16).to_be_bytes());
        }
        put(FRAME, &[3, 0x80]);
        put(FRAME + 0x14, &(FRAME as u32).to_be_bytes());
        // Who is held goes 48 columns ahead and 8 rows up, whoever they are.
        put(0xD_D212, &(LISTS as u32).to_be_bytes());
        put(LISTS, &[0, 0x10]);
        put(LISTS + 0x10, &[0xFF, 0xD0, 0, 8]);
        Memory::plain(data)
    }

    const HOLD: Controls = Controls { stick: RIGHT, buttons: Buttons(3) };

    /// The first one holds the other one.
    fn start_hold(program: &Memory) -> Fight {
        let mut fight = start_near(program);
        for _ in 0..4 {
            fight.step(program, [HOLD, Controls::default()]).unwrap();
        }
        assert!(matches!(
            fight.players[0].action,
            Action::Throw { part: 6, from: From::Floor, .. }
        ));
        assert_eq!(fight.players[1].action, Action::Held { is_ready: true });
        fight
    }

    #[test]
    fn who_is_held_goes_with_the_other_until_they_are_thrown() {
        let program = program_with_holds();
        let mut fight = start_hold(&program);
        let [first, second] = &*fight.players;
        assert_eq!(second.health, HEALTH, "it does not hurt yet");
        assert_eq!(second.column(), first.column() + if first.looks_right { 48 } else { -48 });
        assert_eq!(second.y, FLOOR + (8 << 16));
        // The view does not mind where they are.
        let view = fight.view.x;
        fight.players[1].x = 0x3E0 << 16;
        fight.view.follow(&fight.players);
        assert_eq!(fight.view.x, view);

        fight.players[0].animation.frame.mark = 1;
        fight.step(&program, sticks([NONE; 2])).unwrap();
        let [first, second] = &*fight.players;
        assert!(matches!(first.action, Action::Throw { part: 8, .. }));
        assert!(matches!(second.action, Action::Hurt(_)));
        assert!(second.health < HEALTH, "{}", second.health);
    }

    #[test]
    fn who_is_held_can_get_free() {
        let program = program_with_holds();
        let end = |controls| {
            let mut fight = start_hold(&program);
            fight.step(&program, [HOLD, controls]).unwrap();
            let has_fallen = fight.players[1].harm.has_fallen;
            fight.players[0].animation.frame.mark = 1;
            fight.step(&program, sticks([NONE; 2])).unwrap();
            (has_fallen, HEALTH - fight.players[1].health)
        };
        let (is_held, all) = end(Controls::default());
        let (is_still_held, half) = end(Controls { stick: LEFT, buttons: Buttons(3) });
        assert_eq!((is_held, is_still_held), (true, false));
        assert!(half < all && half > 0, "{half} and {all}");
    }

    #[test]
    fn who_is_far_or_in_the_air_is_not_held() {
        let program = program_with_holds();
        for (away, is_in_air) in [(0x70, false), (0x40, true)] {
            let mut fight = start(&program);
            fight.players[1].x = fight.players[0].x + (away << 16);
            fight.step(&program, sticks([NONE; 2])).unwrap();
            fight.players[1].is_in_air = is_in_air;
            for _ in 0..4 {
                fight.step(&program, [HOLD, Controls::default()]).unwrap();
            }
            assert!(!matches!(fight.players[1].action, Action::Held { .. }), "{away:x}");
            assert_eq!(fight.players[1].health, HEALTH);
        }
    }

    #[test]
    fn who_guards_is_not_hurt() {
        let program = program_with_blows();
        let mut fight = start_near(&program);
        fight.players[1].animation.frame.guard = 1;
        fight.step(&program, [PUNCH, Controls::default()]).unwrap();
        let [_, second] = &*fight.players;
        assert_eq!((second.health, second.harm.reaction), (HEALTH, GUARDED));
        assert_eq!(second.guard.used, 10);
        assert_eq!(second.guard.size, 0x38, "the style A has less of it");
        // It breaks when it cannot take more.
        let mut fight = start_near(&program);
        fight.players[1].animation.frame.guard = 1;
        fight.players[1].guard.used = 0x30;
        fight.step(&program, [PUNCH, Controls::default()]).unwrap();
        fight.step(&program, [Controls::default(); 2]).unwrap();
        let [_, second] = &*fight.players;
        assert!(second.guard.broken > 0);
        assert_eq!((second.guard.used, second.guard.breaks), (0, 1));
        assert!(second.guard.size < 0x38);
    }

    #[test]
    fn an_edge_sends_back_who_hits() {
        let program = program_with_blows();
        let mut fight = start_near(&program);
        for _ in 0..200 {
            fight.step(&program, sticks([RIGHT, RIGHT])).unwrap();
        }
        fight.players[0].x = fight.players[1].x - (0x40 << 16);
        fight.step(&program, sticks([NONE; 2])).unwrap();
        let before = columns(&fight);
        for _ in 0..10 {
            fight.step(&program, [PUNCH, Controls::default()]).unwrap();
        }
        assert_eq!(columns(&fight), [before[0] - 6, before[1]]);
    }

    #[test]
    fn who_loses_falls_and_does_not_get_up() {
        let program = program_with_blows();
        let mut fight = start_near(&program);
        fight.players[1].health = 5;
        let mut highest = 0;
        for _ in 0..300 {
            fight.step(&program, [PUNCH, Controls::default()]).unwrap();
            highest = highest.max(fight.players[1].row());
        }
        let [first, second] = &*fight.players;
        assert!(second.is_beaten() && !first.is_beaten());
        assert_eq!(second.action, Action::Hurt(Hurt::Dead));
        assert!(highest > (FLOOR >> 16) as i16);
        assert_eq!(second.y, FLOOR);
        assert_eq!(fight.round.winner, Some(Winner::Player(0)));
        assert!(matches!(first.action, Action::End(RoundEnd { has_won: true, .. })));
        assert!(fight.round.is_safe());
        // The bars say how it was, without having lost any health.
        let marks = fight.hud.seen.unwrap().map(|one| one.marks);
        assert_eq!((marks[0][0] & won::PERFECT, marks[0][1], marks[1]), (won::PERFECT, 0, [0; 2]));
        // The texts say who has won, and then it is over.
        let mut steps = 0;
        while fight.round.phase != Phase::Over {
            fight.step(&program, sticks([NONE; 2])).unwrap();
            steps += 1;
            assert!(steps < 1000, "{:?} {:?}", fight.round, fight.signs);
        }
        assert!(steps > 200, "{steps}");
    }

    #[test]
    fn a_round_starts_when_the_texts_have_said_so() {
        let program = program();
        let mut fight = start(&program);
        fight.round.phase = Phase::Opening;
        fight.signs.say(&program, Says::Round(0)).unwrap();
        let mut steps = 0;
        while fight.round.phase == Phase::Opening {
            fight.step(&program, sticks([RIGHT, NONE])).unwrap();
            steps += 1;
            assert!(steps < 1000);
        }
        // The announcer has said both things.
        let said = fight.sounds.iter().filter(|one| (0x104..0x110).contains(&one.sounds[1]));
        assert_eq!(said.count(), 2);
        assert!(steps > 150, "{steps}");
        fight.step(&program, sticks([NONE; 2])).unwrap();
        assert_eq!(fight.signs.cue, Cue::Nothing);
    }

    #[test]
    fn nothing_comes_after_the_round_that_decides() {
        let program = program_with_blows();
        for (number, is_last) in [(0, false), (2, false), (LAST_ROUND, true)] {
            let mut fight = start_near(&program);
            fight.round.number = number;
            fight.players.iter_mut().for_each(|one| one.health = -1);
            fight.step(&program, sticks([NONE; 2])).unwrap();
            assert_eq!(fight.round.winner, Some(Winner::Nobody));
            assert_eq!(fight.round.is_last(), is_last, "{number}");
        }
        let mut fight = start_near(&program);
        (fight.round.number, fight.round.marks) = (LAST_ROUND, [[0; 2], [7, 0]]);
        fight.round.take_as_final();
        assert_eq!((fight.round.wins, fight.round.marks), ([1; 2], [[4, 0], [7, 0]]));
    }

    #[test]
    fn a_match_with_draws_is_not_clean() {
        let program = program_with_blows();
        for (number, is_clean) in [(1, true), (2, false)] {
            let mut fight = start_near(&program);
            (fight.round.number, fight.round.wins) = (number, [1, 0]);
            fight.players[1].health = -1;
            fight.step(&program, sticks([NONE; 2])).unwrap();
            assert_eq!(fight.round.is_clean(), is_clean);
        }
    }

    #[test]
    fn the_winner_of_a_match_has_one_more_and_the_other_one_none() {
        let program = program_with_blows();
        let mut fight = start_near(&program);
        (fight.round.wins, fight.round.streaks) = ([1, 1], [2, 5]);
        fight.players[1].health = -1;
        fight.step(&program, sticks([NONE; 2])).unwrap();
        assert_eq!((fight.round.wins, fight.round.streaks), ([2, 1], [3, 0]));
    }

    #[test]
    fn the_bars_are_only_seen_over_the_stage_or_while_a_guard_breaks() {
        let program = program();
        let mut fight = start(&program);
        assert!(fight.shows_hud());
        fight.round.finish = Some(Finish::new(0));
        assert!(!fight.shows_hud());
        fight.round.finish = None;
        fight.flash = 3;
        assert!(fight.cover().is_some() && fight.shows_hud());
    }

    #[test]
    fn a_game_never_starts_with_the_same_number_for_ever() {
        let start = Random::after(0);
        let mut random = start;
        random.roll();
        let mut numbers = 1;
        while random != start {
            random.roll();
            numbers += 1;
        }
        assert_eq!(numbers, 43_534);
        assert_eq!(Random::after(numbers as u16), start);
        // From this one there would be nothing else.
        let mut stuck = Random(1);
        assert_eq!((stuck.roll(), stuck), (1, Random(1)));
    }

    #[test]
    fn after_the_last_blow_all_is_slower() {
        let program = program_with_blows();
        let mut fight = start_near(&program);
        fight.players[1].health = 5;
        for _ in 0..30 {
            fight.step(&program, [PUNCH, Controls::default()]).unwrap();
        }
        assert!(fight.players[1].is_beaten());
        let mut still = 0;
        for _ in 0..40 {
            let before = fight.players[1].clone();
            fight.step(&program, sticks([NONE; 2])).unwrap();
            let after = &fight.players[1];
            if fight.round.is_still {
                still += 1;
                assert_eq!((after.animation, after.y), (before.animation, before.y));
            }
        }
        // They move in one of every three steps.
        assert!((25..30).contains(&still), "{still}");
    }

    /// Only the players and some lights look at it (`$15C`).
    #[test]
    fn what_the_characters_leave_does_not_go_slower() {
        const LIST: usize = 0x20_44B0;
        let mut data = bytes(&program_with_blows());
        let mut put = |at: usize, bytes: &[u8]| data[at..at + bytes.len()].copy_from_slice(bytes);
        for i in 0..0x100 {
            put(LIST + 2 * i, &[2, 0]);
        }
        // Eight pictures of two steps, and then the one that ends.
        for i in 0..8 {
            put(LIST + 0x200 + 8 * i, &[2, 0]);
        }
        put(LIST + 0x240, &[2, 0x80]);
        let program = Memory::plain(data);
        let steps = [1, -1].map(|health| {
            let mut fight = start_near(&program);
            let pole = effects::pole(&fight.players[0]);
            fight.effects.extend(&mut vec![pole]);
            fight.players[1].health = health;
            let mut still = 0;
            for steps in 0..200 {
                if fight.effects.count() == 0 {
                    return (steps, still > 0);
                }
                fight.step(&program, sticks([NONE; 2])).unwrap();
                still += u32::from(fight.round.is_still);
            }
            panic!("it does not end");
        });
        let [usual, slow] = steps;
        assert!(usual.0 > 10 && !usual.1 && slow == (usual.0, true), "{steps:?}");
    }

    #[test]
    fn when_the_time_is_over_who_has_more_health_wins() {
        let program = program_with_blows();
        let mut fight = start(&program);
        [fight.round.time, fight.round.ticks] = [0, 1];
        fight.players[0].health = 0x20;
        for _ in 0..20 {
            fight.step(&program, sticks([NONE; 2])).unwrap();
        }
        assert!(fight.round.is_time_over);
        assert_eq!(fight.round.winner, Some(Winner::Player(1)));
        let has_won = fight.players.each_ref().map(|one| match one.action {
            Action::End(end) => end.has_won,
            _ => panic!("they go on fighting"),
        });
        assert_eq!(has_won, [false, true]);
        assert_eq!(fight.round.marks, [[0; 2], [won::BY_TIME, 0]]);
    }

    #[test]
    fn the_clock_goes_on_every_some_steps() {
        let program = program_with_blows();
        let mut fight = start(&program);
        for _ in 0..0x3B {
            assert_eq!(fight.round.time, 99);
            fight.step(&program, sticks([NONE; 2])).unwrap();
        }
        assert_eq!(fight.round.time, 98);
    }

    #[test]
    fn two_blows_at_the_same_time_hit_both() {
        let program = program_with_blows();
        let mut fight = start_near(&program);
        fight.step(&program, [PUNCH; 2]).unwrap();
        // Each one was stopped while hitting, so it hurts more, but the second one is already hurt when their blow lands.
        let [first, second] = &*fight.players;
        assert!(first.health < HEALTH && second.health < HEALTH);
        assert!(first.harm.is_counter && second.harm.is_counter);
        // When each one starts to be hurt, the other one can recover in the air.
        assert!(first.harm.cannot_recover && second.harm.cannot_recover);
        fight.step(&program, sticks([NONE; 2])).unwrap();
        assert!(fight.players.iter().all(|one| !one.harm.cannot_recover));
    }

    #[test]
    fn a_motion_starts_a_special_move() {
        /// Down, down and forward, forward with a punch.
        const LIST: usize = 0x2_E104;
        let memory = program_with_blows();
        let mut data = bytes(&memory);
        for (at, word) in [4_u16, 6, 0x12, 0x700].into_iter().enumerate() {
            data[LIST + 2 * at..][..2].copy_from_slice(&word.to_be_bytes());
        }
        data[0x2_DE9C..0x2_DEFC].fill(10);
        let program = Memory::plain(data);
        let mut fight = start(&program);
        let down = Stick { down: true, ..NONE };
        let punch = Controls { stick: RIGHT, buttons: Buttons(Buttons::WEAK_PUNCH) };
        for stick in [down, Stick { right: true, ..down }, RIGHT] {
            let controls = Controls { stick, ..Controls::default() };
            fight.step(&program, [controls, Controls::default()]).unwrap();
        }
        fight.step(&program, [punch, Controls::default()]).unwrap();
        let special = Special { id: 2, is_super: false };
        assert_eq!(fight.players[0].action, Action::Special { special, part: 2 });
        assert_eq!(fight.players[0].last_strength, 0);
    }

    #[test]
    fn the_random_numbers_are_those_of_the_game() {
        let mut random = Random(0x1234);
        let rolled: Vec<u8> = (0..3).map(|_| random.roll()).collect();
        assert_eq!(rolled, [0x6A, 0x0D, 0xF6]);
    }

    #[test]
    fn special_moves_start_and_do_not_fail() {
        const HONDA: u8 = 24;
        const BLANKA: u8 = 25;
        const MIKA: u8 = 26;
        const CODY: u8 = 27;
        const VEGA: u8 = 28;
        const KARIN: u8 = 29;
        const JUNI: u8 = 30;
        const JULI: u8 = 31;
        const BISON: u8 = 10;
        const ROLENTO: u8 = 14;
        const GEN: [u8; 2] = [17, 19];
        const OWN: [u8; 12] =
            [HONDA, BLANKA, MIKA, CODY, VEGA, KARIN, JUNI, JULI, BISON, ROLENTO, GEN[0], GEN[1]];
        let memory = program();
        let mut data = bytes(&memory);
        for table in [0xD_D412, 0xD_D092, 0xD_D012] {
            for index in OWN {
                data.copy_within(table..table + 4, table + 4 * usize::from(index));
            }
        }
        let program = Memory::plain(data);
        let mut ended = 0;
        for index in [0, 1, 2, 3].into_iter().chain(OWN) {
            for id in (0..0x2C).step_by(2) {
                let special = Special { id, is_super: false };
                let mut fight = start(&program);
                fight.players[0].character.index = index;
                if moves::script(index, special).is_none() {
                    continue;
                }
                fight.players[0].action = Action::Special { special, part: 0 };
                for _ in 0..200 {
                    fight.step(&program, sticks([NONE; 2])).unwrap();
                }
                ended += u32::from(!matches!(fight.players[0].action, Action::Special { .. }));
            }
        }
        // The others wait for something that this program does not have.
        assert!(ended > 10, "{ended}");
    }

    #[test]
    fn a_round_starts_with_a_white_picture() {
        let program = program();
        let mut fight = start(&program);
        fight.round.phase = Phase::Opening;
        fight.signs.say(&program, Says::Round(0)).unwrap();
        let mut whites = 0;
        while fight.round.phase == Phase::Opening {
            fight.view.all_pictures = fight.view.all_pictures.wrapping_add(1);
            fight.step(&program, sticks([NONE; 2])).unwrap();
            whites += u32::from(fight.white.is_seen());
        }
        assert_eq!((whites, fight.white.is_seen()), (1, false));
    }

    /// It is one picture later than what has caused it, and the steps for the same picture count as one.
    #[test]
    fn a_counter_makes_two_pictures_white() {
        let mut white = White::default();
        let seen = [(1, true), (2, true), (3, false), (4, false)].map(|(picture, stays)| {
            white.start(picture);
            white.stays = stays;
            white.is_seen()
        });
        assert_eq!(seen, [false, true, true, false]);
        white.start(5);
        white.is_new = true;
        white.start(5);
        assert!(white.is_seen(), "it is for the same picture");
        white.start(6);
        assert!(!white.is_seen());
    }

    #[test]
    fn a_light_makes_the_next_two_pictures_white() {
        let program = program();
        let mut fight = start(&program);
        let light = effects::last_shake(&fight.players[0]);
        fight.players[0].made.extend(light);
        fight.collect_effects();
        let whites = [0; 5].map(|_| {
            fight.view.all_pictures = fight.view.all_pictures.wrapping_add(1);
            fight.step(&program, sticks([NONE; 2])).unwrap();
            fight.white.is_seen()
        });
        assert_eq!(whites, [false, true, true, false, false]);
    }
}
