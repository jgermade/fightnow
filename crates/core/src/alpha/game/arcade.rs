//! The game of the arcade: the screens around the fights of *Street Fighter Alpha 3*, and who plays.

use super::{
    Bout, Game,
    attract::{Tour, all_buttons},
    chat::Chat,
};
use crate::{
    DataError,
    alpha::{
        AlphaSet,
        character::{Character, Style},
        fight::{HEALTH, Winner},
        ladder::{Ladder, Way},
        picture::{Frame, Picture},
        records::Records,
        scene,
        screens::{
            Backdrop, Beaten, Choose, Contender, Crowned, Ending, Enters, GoingOn, Leaving, Logo,
            Map, Moment, Opening, Over, Prologue, Quote, Ranking, Route, STARTS, SURVIVES, Score,
            Tint, Title, Versus, Whose, Wipe, Won, put_plain_colors, starts, tiles, words,
        },
        secret::Secret,
        sound::orders,
        stage::Mode,
    },
    fight::input,
    rom::Memory,
    smooth::Canvas,
    sound::second,
    video::{Object, SCREEN},
};
use alloc::{boxed::Box, vec, vec::Vec};

/// What is seen instead of a fight.
enum Screen {
    Title(Title),
    Choose(Choose),
    Prologue(Prologue),
    Map(Box<Map>),
    Versus(Versus),
    /// Over the stage where they have fought, as the next two.
    Quote(Quote),
    GoingOn(GoingOn),
    Over(Over),
    Ending(Box<Ending>),
    Crowned(Box<Crowned>),
    Logo(Logo),
    Opening(Box<Opening>),
    Ranking(Box<Ranking>),
}

/// What is kept of each player.
#[derive(Clone, Copy)]
pub(super) struct Seat {
    is_playing: bool,
    /// Who they have, or had before losing.
    contender: Contender,
    ladder: Option<Ladder>,
    /// Their story has been told (`$149`).
    is_told: bool,
    /// What they have already talked about, as a bit for each moment.
    pub(super) talks: u8,
    /// How many times they have lost against the computer.
    lost: u8,
    /// How they play, if they held some of the buttons when they came.
    secret: Option<Secret>,
    /// The health that is left for the next fight, if there is only a round with each opponent (`$154`).
    health: i16,
    /// Their points after the last fight that they won, and how many persons they had beaten one after the other the last time.
    won: (u32, u8),
    /// How many they have beaten since they lost.
    streak: u8,
}

/// All that goes on around the fights.
pub(super) struct Arcade {
    /// Nothing during a fight.
    screen: Option<Screen>,
    /// What covers a screen to show the next one, which is still.
    wipe: Option<Wipe>,
    backdrop: Backdrop,
    map_backdrop: Backdrop,
    /// The map as it was before: what is behind is seen two steps later than the rest.
    map_before: [(i16, bool); 2],
    /// The colors that there were before the screen put its own.
    colors: Vec<u16>,
    pub(super) seats: [Seat; 2],
    /// What is said over the current fight.
    pub(super) chat: Option<Chat>,
    /// Who plays has just pressed some button, or the one of the start.
    pub(super) pressed: [bool; 2],
    /// Who comes once everything is covered.
    joining: Option<usize>,
    /// It is covered because nothing is said between two fights, and this comes then.
    follows: Option<Next>,
    /// Who has just lost, and can go on.
    asked: Option<usize>,
    /// Whose style covers the screens (`$130`).
    champion: usize,
    /// The background that the screens have (`$176`).
    look: u8,
    /// The last thing that the announcer has said of a match.
    remark: u8,
    /// Where the last fight was (`$172`).
    last_stage: u8,
    speed: u8,
    clock: u8,
    held: [u16; 2],
    /// There is nothing behind.
    is_empty: bool,
    pub(super) tour: Tour,
}

/// Those who are hidden can also come at random, as in a machine that has been on for some days (`$EE`).
const HAS_ALL: bool = true;

/// Buttons of the machine (`0xAF70`).
const BUTTONS: u16 = 0x7700;
/// Those of the start are not among what the screens look at.
const PAD: u16 = BUTTONS | 0xF;

impl Seat {
    /// Nobody, who would start at one of the first two characters.
    fn new(side: usize) -> Self {
        let character = Character { index: side as u8, style: Style::A, is_bare: false };
        let contender = Contender { character, has_kick_colors: false, hides_style: false };
        Self {
            is_playing: false,
            contender,
            ladder: None,
            is_told: false,
            talks: 0,
            lost: 0,
            secret: None,
            health: HEALTH,
            won: (0, 0),
            streak: 0,
        }
    }
}

impl Arcade {
    /// At the title.
    pub(super) fn new(program: &Memory) -> Result<Self, DataError> {
        const COLORS: usize = 0x800;
        Ok(Self {
            screen: Some(Screen::Title(Title::new(program)?)),
            wipe: None,
            backdrop: Backdrop::new(program, false)?,
            map_backdrop: Backdrop::new(program, true)?,
            map_before: [(0, true); 2],
            colors: vec![0; COLORS],
            seats: [0, 1].map(Seat::new),
            chat: None,
            pressed: [false; 2],
            joining: None,
            follows: None,
            asked: None,
            champion: 0,
            look: 0,
            remark: 0xFF,
            last_stage: 0,
            speed: 1,
            clock: 0,
            held: [!0; 2],
            is_empty: false,
            tour: Tour::new(program)?,
        })
    }

    /// Pictures that have gone by.
    pub(super) fn clock(&self) -> u8 {
        self.clock
    }

    /// The steps of a picture depend on it (`0xAC12`).
    pub(super) fn speed(&self) -> u8 {
        self.speed
    }

    /// Who plays, if there is only one.
    fn lone_player(&self) -> Option<usize> {
        match self.seats.map(|one| one.is_playing) {
            [true, false] => Some(0),
            [false, true] => Some(1),
            _ => None,
        }
    }

    /// The opponents of who plays alone.
    pub(super) fn ladder(&self) -> Option<Ladder> {
        self.lone_player().and_then(|side| self.seats[side].ladder)
    }

    pub(super) fn waits_for_start(&self) -> bool {
        match &self.screen {
            Some(Screen::Title(title)) => !title.is_leaving(),
            Some(Screen::GoingOn(_)) => true,
            Some(Screen::Quote(_)) => self.asked.is_some(),
            _ => self.is_touring(),
        }
    }

    /// Something is seen because nobody plays, but for the title.
    pub(super) fn is_touring(&self) -> bool {
        self.tour.is_demo()
            || matches!(
                &self.screen,
                Some(Screen::Logo(_) | Screen::Opening(_) | Screen::Ranking(_))
            )
    }

    /// What a player has done, once they do not play any more.
    fn score(&self, player: usize) -> Score {
        let seat = &self.seats[player];
        let Contender { character, has_kick_colors, .. } = seat.contender;
        let (score, beaten) = seat.won;
        Score { player: character, has_kick_colors, score, beaten }
    }

    pub(super) fn is_invited(&self, player: usize) -> bool {
        let is_open = match &self.screen {
            Some(
                Screen::Title(_)
                | Screen::GoingOn(_)
                | Screen::Over(_)
                | Screen::Ending(_)
                | Screen::Crowned(_),
            ) => false,
            Some(Screen::Quote(_)) => self.asked.is_none(),
            _ => !self.is_touring(),
        };
        // Who writes their name has to end.
        let is_free = self.tour.leaving[player].as_ref().is_none_or(Leaving::is_counting);
        is_open && is_free && self.wipe.is_none() && !self.seats[player].is_playing
    }

    /// The words at the side of who can come.
    fn asks(&self, program: &Memory) -> Result<Vec<Object>, DataError> {
        let mut objects = Vec::new();
        let is_fight = self.screen.is_none();
        let counts = |side: usize| is_fight && self.tour.leaving[side].is_some();
        let survives = |one: &Seat| one.is_playing && one.secret == Some(Secret::Survival);
        let asks = if self.seats.iter().any(survives) { SURVIVES } else { STARTS };
        for side in (0..2).filter(|side| self.is_invited(*side) && !counts(*side)) {
            objects.extend(words(program, side, asks)?);
        }
        let is_ending = matches!(self.screen, Some(Screen::Ending(_) | Screen::Crowned(_)));
        objects.extend(self.tour.list(program, is_ending, is_fight)?);
        if self.tour.is_demo() && self.clock & 0x20 == 0 {
            objects.extend(starts(program)?);
        }
        Ok(objects)
    }

    /// Whoever comes starts from nothing, but for who has just lost.
    pub(super) fn sit(&mut self, player: usize) {
        let secret = Secret::of(self.held[player]);
        let goes_on = self.asked.take() == Some(player);
        if self.tour.leaving[player].take().is_none() && !goes_on {
            self.seats[player] = Seat::new(player);
        }
        self.seats[player].is_playing = true;
        self.seats[player].secret = secret;
        // It is told again to who has chosen again.
        self.seats[player].is_told = false;
        self.seats[player].talks = 0;
        self.chat = None;
    }

    /// Everybody who plays chooses, but for those who have already done it.
    fn choose(&mut self, are_new: [bool; 2], is_back: bool) {
        let choosers = [0, 1].map(|side| {
            let seat = &self.seats[side];
            seat.is_playing.then_some(if are_new[side] {
                Enters::Chooses(seat.contender.character.index)
            } else {
                Enters::Has(seat.contender)
            })
        });
        let mut screen = Choose::new(choosers, self.look, self.clock, HAS_ALL, is_back);
        for side in (0..2).filter(|side| self.seats[*side].secret == Some(Secret::Saikyo)) {
            screen.keep_to_x(side);
        }
        self.screen = Some(Screen::Choose(screen));
    }

    /// The colors are the usual ones, as bright as they can be.
    fn light(&mut self, program: &Memory) -> Result<(), DataError> {
        const BRIGHT: u16 = 0xF000;
        self.colors.fill(BRIGHT);
        put_plain_colors(program, &mut self.colors)
    }

    /// Goes on for a step of what covers the screens.
    fn step_wipe(
        &mut self,
        program: &Memory,
        is_pressed: bool,
        says: &mut Vec<second::Order>,
    ) -> Result<(), DataError> {
        if let Some(wipe) = &mut self.wipe {
            wipe.step(program, is_pressed)?;
            says.extend(wipe.take_order());
            if wipe.is_over() {
                self.wipe = None;
            }
        }
        Ok(())
    }
}

/// What a screen leads to.
pub(super) enum Next {
    /// Who has started at the title, or comes to it again, chooses.
    Choose,
    /// The next match, from its story.
    Match,
    /// The same, once the story has been told.
    Map,
    Versus,
    Fight,
    GoingOn,
    Over,
    /// Nobody plays any more.
    Leave,
    /// What is seen then, one after the other.
    Logo(Whose),
    Opening,
    Demo,
    Best,
}

impl Game {
    /// Goes on for a picture of the screens around the fights. Returns false during a fight.
    pub(super) fn step_screen(&mut self, inputs: [u16; 2]) -> Result<bool, DataError> {
        let Some(arcade) = &mut self.arcade else { return Ok(false) };
        let before = core::mem::replace(&mut arcade.held, inputs);
        let pads = [0, 1].map(|side| [inputs[side], before[side]].map(pad));
        let pressed = [0, 1].map(|side| inputs[side] & !before[side]);
        let starts = pressed.map(|one| one & input::START != 0);
        let are_pressed = pads.map(|[now, before]| now & !before & BUTTONS != 0);
        let plays = arcade.seats.map(|one| one.is_playing);
        let is_pressed = (0..2).any(|side| plays[side] && are_pressed[side]);
        arcade.clock = arcade.clock.wrapping_add(1);
        arcade.pressed = [is_pressed, (0..2).any(|side| plays[side] && starts[side])];

        if self.start_from_tour(starts)? {
            return Ok(true);
        }
        self.step_demo()?;
        let program = &self.set.program;
        let Some(arcade) = &mut self.arcade else { return Ok(false) };
        let buttons = [0, 1].map(|side| [inputs[side], pressed[side]].map(all_buttons));
        let is_fight = arcade.screen.is_none() && arcade.wipe.is_none();
        let is_ending = matches!(arcade.screen, Some(Screen::Ending(_) | Screen::Crowned(_)));
        arcade.tour.step_leaving(program, buttons, is_fight, is_ending)?;

        let comes = (0..2).find(|side| starts[*side] && arcade.is_invited(*side));
        if let Some(player) = comes {
            if let Some(Screen::Choose(screen)) = &arcade.screen {
                // They choose together.
                let chosen = screen.chosen();
                arcade.sit(player);
                for (seat, chosen) in arcade.seats.iter_mut().zip(chosen) {
                    seat.contender = chosen.unwrap_or(seat.contender);
                }
                arcade.choose([true; 2], false);
            } else {
                const MUSIC: u16 = 3;
                let style = arcade.seats[arcade.champion].contender.character.style;
                arcade.joining = Some(player);
                arcade.wipe = Some(Wipe::new(program, style)?);
                self.sound.send(orders::STOP_MUSIC);
                self.sound.send(orders::track(MUSIC));
            }
        }

        let mut says = Vec::new();
        arcade.step_wipe(program, is_pressed, &mut says)?;
        let is_covered = arcade.wipe.as_ref().is_some_and(Wipe::is_covered);
        if let Some(player) = arcade.joining.filter(|_| is_covered) {
            arcade.joining = None;
            arcade.sit(player);
            arcade.light(program)?;
            arcade.choose([player == 0, player == 1], true);
        }
        if let Some(next) = arcade.follows.take_if(|_| is_covered) {
            says.into_iter().for_each(|order| self.sound.send(order));
            self.open(next)?;
            return Ok(true);
        }
        let chooses = matches!(arcade.screen, Some(Screen::Choose(_)));
        if arcade.wipe.is_some() && !(chooses && is_covered) {
            says.into_iter().for_each(|order| self.sound.send(order));
            if arcade.screen.is_none() && arcade.joining.is_none() {
                self.fight.rest_in(program, &mut self.stage, false)?;
            }
            return Ok(true);
        }

        let random = &mut self.fight.random;
        let mut next = None;
        match &mut arcade.screen {
            None => return Ok(false),
            Some(Screen::Title(screen)) => {
                screen.step(starts != [false; 2]);
                says.extend(screen.take_orders());
                let (is_over, is_ignored) = (screen.is_over(), screen.is_ignored());
                for player in (0..2).filter(|side| starts[*side]) {
                    arcade.sit(player);
                }
                next = if is_over { Some(Next::Choose) } else { is_ignored.then_some(Next::Demo) };
            }
            Some(Screen::Choose(screen)) => {
                screen.step(program, pads, random)?;
                says.extend(screen.take_orders());
                if screen.is_over() {
                    arcade.speed = screen.speed();
                    for (seat, chosen) in arcade.seats.iter_mut().zip(screen.chosen()) {
                        seat.contender = chosen.unwrap_or(seat.contender);
                    }
                    next = Some(Next::Match);
                }
            }
            Some(Screen::Prologue(screen)) => {
                let is_skipped = (0..2).any(|side| plays[side] && starts[side]);
                screen.step(program, is_pressed, is_skipped)?;
                says.extend(screen.take_orders());
                next = screen.is_over().then_some(Next::Map);
            }
            Some(Screen::Map(screen)) => {
                arcade.map_before = [arcade.map_before[1], (screen.height(), screen.is_other())];
                screen.step(program, is_pressed)?;
                next = screen.is_over().then_some(Next::Versus);
            }
            Some(Screen::Versus(screen)) => {
                screen.step(program, is_pressed)?;
                says.extend(screen.take_order());
                if screen.is_over() {
                    arcade.wipe = screen.wipe().cloned();
                    next = Some(Next::Fight);
                }
            }
            Some(Screen::Quote(screen)) => {
                // Somebody has to be able to leave it if the computer has won.
                let is_pressed = is_pressed || arcade.asked.is_some_and(|side| are_pressed[side]);
                screen.step(program, is_pressed, random)?;
                says.extend(screen.take_orders());
                if screen.is_over() {
                    arcade.wipe = screen.wipe().cloned();
                    next = Some(if arcade.asked.is_some() {
                        Next::GoingOn
                    } else if arcade.seats.iter().any(|seat| seat.is_playing) {
                        Next::Match
                    } else {
                        Next::Leave
                    });
                }
            }
            Some(Screen::GoingOn(screen)) => {
                screen.step(program, arcade.asked.is_some_and(|side| are_pressed[side]))?;
                says.extend(screen.take_orders());
                if screen.is_over() {
                    if let Some(player) = arcade.asked {
                        arcade.tour.leave(player, arcade.score(player), false);
                    }
                    next = Some(Next::Over);
                }
            }
            Some(Screen::Over(screen)) => {
                screen.step(are_pressed != [false; 2]);
                says.extend(screen.take_orders());
                let is_left = arcade.tour.leaving.iter().all(Option::is_none);
                next = (screen.is_over() && is_left).then_some(Next::Leave);
            }
            Some(Screen::Ending(ending)) => {
                ending.step(program, u16::from_be_bytes([arcade.clock; 2]), random)?;
                says.extend(ending.take_sounds());
                let is_skipped = starts[arcade.champion];
                next = (ending.is_over() || is_skipped).then_some(Next::Over);
            }
            Some(Screen::Crowned(screen)) => {
                screen.step(program)?;
                says.extend(screen.take_orders());
                let is_skipped = starts[arcade.champion];
                next = (screen.is_over() || is_skipped).then_some(Next::Over);
            }
            Some(Screen::Logo(screen)) => {
                screen.step();
                says.extend(screen.take_orders());
                next = screen.is_over().then_some(match screen.whose() {
                    Whose::Sound => Next::Logo(Whose::Makers),
                    Whose::Makers => Next::Opening,
                });
            }
            Some(Screen::Opening(screen)) => {
                screen.step(program)?;
                *random = screen.random();
                says.extend(screen.take_orders());
                next = screen.is_over().then_some(Next::Demo);
            }
            Some(Screen::Ranking(screen)) => {
                screen.step(program)?;
                says.extend(screen.take_orders());
                if screen.is_over() {
                    arcade.tour.records.forget_new_of(screen.which());
                    next = Some(Next::Logo(arcade.tour.go_round()));
                }
            }
        }
        // One of them goes on, or the other one starts.
        let is_asked = matches!(arcade.screen, Some(Screen::GoingOn(_) | Screen::Quote(_)))
            && arcade.asked.is_some();
        if let Some(player) = (0..2).find(|side| is_asked && starts[*side]) {
            let is_back = arcade.asked == Some(player);
            arcade.sit(player);
            next = Some(Next::Choose);
            if is_back {
                self.go_on(player)?;
            }
        }
        says.into_iter().for_each(|order| self.sound.send(order));
        if let Some(next) = next {
            self.open(next)?;
        } else if !matches!(
            self.arcade.as_ref().and_then(|arcade| arcade.screen.as_ref()),
            Some(
                Screen::Title(_)
                    | Screen::Choose(_)
                    | Screen::Ending(_)
                    | Screen::Crowned(_)
                    | Screen::Logo(_)
                    | Screen::Opening(_)
                    | Screen::Ranking(_)
            )
        ) {
            self.fight.rest_in(&self.set.program, &mut self.stage, true)?;
        }
        Ok(true)
    }

    /// Somebody who has lost plays again: it is easier, and the last digits of the score say how many times (`0x7EE8`).
    fn go_on(&mut self, player: usize) -> Result<(), DataError> {
        let program = &self.set.program;
        let Some(arcade) = &mut self.arcade else { return Ok(()) };
        let seat = &mut arcade.seats[player];
        if let Some(rank) = &mut self.rank {
            let beaten = seat.ladder.map_or(0, |ladder| ladder.beaten());
            rank.go_on(program, beaten, seat.lost, &mut self.fight.random)?;
        }
        seat.lost = seat.lost.saturating_add(1);
        super::count_lost(&mut self.fight.players[player].score);
        Ok(())
    }

    /// Starts one of the screens, or the one that comes after it.
    pub(super) fn open(&mut self, next: Next) -> Result<(), DataError> {
        let program = &self.set.program;
        let Some(arcade) = &mut self.arcade else { return Ok(()) };
        let random = &mut self.fight.random;
        match next {
            Next::Leave => {
                let colors = core::mem::take(&mut arcade.colors);
                let mut tour = core::mem::replace(&mut arcade.tour, Tour::new(program)?);
                tour.start_again();
                **arcade = Arcade { clock: arcade.clock, colors, tour, ..Arcade::new(program)? };
                arcade.held = [!0; 2];
                self.rank = self.playing.rank(program)?;
                self.fight.round = Default::default();
                self.sound.send(orders::STOP_MUSIC);
                self.open(Next::Best)
            }
            Next::Logo(whose) => {
                arcade.light(program)?;
                arcade.screen = Some(Screen::Logo(Logo::new(program, whose)?));
                Ok(())
            }
            Next::Opening => {
                arcade.light(program)?;
                let mut screen = Opening::new(arcade.tour.tale(), *random);
                screen.set_luck(*random, arcade.clock);
                arcade.screen = Some(Screen::Opening(screen.into()));
                Ok(())
            }
            Next::Demo => {
                arcade.screen = None;
                self.start_demo()
            }
            Next::Best => {
                arcade.light(program)?;
                let which = arcade.tour.choose_table();
                let records = &arcade.tour.records;
                let screen = Ranking::new(program, records, which, Records::SEEN, arcade.look)?;
                arcade.screen = Some(Screen::Ranking(screen.into()));
                Ok(())
            }
            Next::Choose => {
                let are_new = arcade.seats.map(|one| one.is_playing);
                for side in (0..2).filter(|side| arcade.seats[*side].ladder.is_none()) {
                    self.fight.players[side].score = 0;
                    self.fight.round.streaks[side] = 0;
                }
                arcade.light(program)?;
                arcade.choose(are_new, false);
                Ok(())
            }
            Next::Match => {
                arcade.light(program)?;
                let Some(side) = arcade.lone_player() else {
                    // Two players go straight to it, in the stage of who has come last.
                    let new = [0, 1].map(|side| arcade.seats[side].ladder.is_none());
                    let challenger = usize::from(new == [false, true]);
                    arcade.champion = 1 - challenger;
                    let players = arcade.seats.map(|one| one.contender.character);
                    let kicks = arcade.seats.map(|one| one.contender.has_kick_colors);
                    let secrets = arcade.seats.map(|one| one.secret);
                    let stage = Ladder::home(program, players[challenger].index)?;
                    for (seat, player) in arcade.seats.iter_mut().zip(players) {
                        // From now on they are not new.
                        if seat.ladder.is_none() {
                            seat.ladder = Some(Ladder::new(program, player.index, random)?);
                        }
                    }
                    self.current = Bout {
                        players,
                        partner: None,
                        kicks,
                        secrets,
                        stage,
                        computer: None,
                        is_special: false,
                        survived: None,
                    };
                    return self.open(Next::Versus);
                };
                arcade.champion = side;
                let seat = &mut arcade.seats[side];
                let own = seat.contender;
                let index = own.character.index;
                let ladder = match seat.ladder {
                    Some(ladder) => ladder.with(program, index)?,
                    None if seat.secret == Some(Secret::Survival) => {
                        Ladder::survival(program, random)?
                    }
                    None => Ladder::new(program, index, random)?,
                };
                seat.ladder = Some(ladder);
                let survives = ladder.way() == Way::Survival;
                let is_told = core::mem::replace(&mut seat.is_told, true);
                let (index, style) = ladder.opponent();
                let opponent = Character { index, style, is_bare: false };
                let mut players = [own.character; 2];
                players[1 - side] = opponent;
                // The computer takes other colors than those of the same character (`0x923C`).
                let mut kicks = [own.has_kick_colors; 2];
                kicks[1 - side] = opponent == own.character && !own.has_kick_colors;
                let mut secrets = [None; 2];
                secrets[side] = seat.secret;
                self.current = Bout {
                    players,
                    partner: super::partner(&ladder),
                    kicks,
                    secrets,
                    stage: ladder.stage(),
                    computer: Some(1 - side),
                    is_special: ladder.is_against_other(),
                    survived: survives.then_some((ladder.beaten() as u8, seat.health)),
                };
                if survives {
                    return self.open(Next::Versus);
                }
                if is_told {
                    return self.open(Next::Map);
                }
                let screen = Prologue::new(program, own, side as u8, arcade.look, random)?;
                arcade.screen = Some(Screen::Prologue(screen));
                self.sound.send(orders::FADE_CHOICE);
                Ok(())
            }
            Next::Map => {
                let Some((side, ladder)) = arcade.lone_player().zip(arcade.ladder()) else {
                    return self.open(Next::Versus);
                };
                if ladder.is_special() {
                    return self.open(Next::Versus);
                }
                let route = Route {
                    player: arcade.seats[side].contender,
                    side: side as u8,
                    look: arcade.look,
                    opponents: ladder.opponents(),
                    beaten: ladder.beaten() as u8,
                    stages: [ladder.stage(), arcade.last_stage],
                };
                arcade.map_before = [(0, true); 2];
                arcade.screen =
                    Some(Screen::Map(Map::new(program, route, arcade.clock & 1)?.into()));
                Ok(())
            }
            Next::Versus => {
                // The guards are a surprise the first time (`0x1F1F6`).
                let hidden = arcade.lone_player().and_then(|side| {
                    let ladder = arcade.ladder().filter(Ladder::is_guarded)?;
                    let is_known = arcade.seats[side].talks & Moment::Guard.bit() != 0;
                    let (index, style) = ladder.expected();
                    (!is_known).then_some(Character { index, style, is_bare: false })
                });
                let contenders = [0, 1].map(|side| {
                    const LAST: [u8; 4] = [10, 21, 30, 31];
                    let hidden = hidden.filter(|_| self.current.computer == Some(side));
                    let character = hidden.unwrap_or(self.current.players[side]);
                    let is_alone = self.current.computer == Some(side);
                    Contender {
                        character,
                        has_kick_colors: self.current.kicks[side],
                        hides_style: is_alone && LAST.contains(&character.index),
                    }
                });
                let way = arcade.clock & 3;
                let mut screen =
                    Versus::new(program, contenders, arcade.champion, way, arcade.look)?;
                if self.will_chat()? {
                    screen.expect_talk();
                }
                if let Some(arcade) = &mut self.arcade {
                    arcade.screen = Some(Screen::Versus(screen));
                }
                Ok(())
            }
            Next::Fight => {
                arcade.screen = None;
                arcade.last_stage = self.current.stage;
                self.start_bout()?;
                if !self.chat_before()? {
                    self.sound.send(orders::FADE_SCREEN);
                }
                Ok(())
            }
            Next::GoingOn => {
                let AlphaSet { program, .. } = &self.set;
                arcade.colors = scene::colors(program, &self.fight, &self.stage)?;
                if let Some(Screen::Quote(quote)) = &arcade.screen {
                    quote.paint(program, &mut arcade.colors)?;
                }
                let winner = 1 - arcade.asked.unwrap_or(0);
                let winner = Contender {
                    character: self.current.players[winner],
                    has_kick_colors: self.current.kicks[winner],
                    hides_style: false,
                };
                arcade.wipe = None;
                arcade.screen = Some(Screen::GoingOn(GoingOn::new(program, winner, arcade.look)?));
                Ok(())
            }
            Next::Over => {
                match &arcade.screen {
                    Some(Screen::GoingOn(screen)) => screen.paint(program, &mut arcade.colors)?,
                    // It is not over a fight.
                    _ => {
                        arcade.is_empty = true;
                        arcade.backdrop = Backdrop::empty(program)?;
                        arcade.light(program)?;
                    }
                }
                arcade.asked = None;
                arcade.screen = Some(Screen::Over(Over::new(program, arcade.look)?));
                Ok(())
            }
        }
    }

    /// The last round has ended: who has won talks, or their story ends if there is nobody else to beat.
    pub(super) fn end_bout(&mut self) -> Result<(), DataError> {
        let program = &self.set.program;
        let Some(arcade) = &mut self.arcade else { return Ok(()) };
        let round = &self.fight.round;
        // Nobody wins when the last round is a draw. Then who plays alone loses, and otherwise who was there before stays.
        let winner = match round.winner {
            Some(Winner::Player(side)) => usize::from(side),
            _ => self.current.computer.unwrap_or(arcade.champion),
        };
        let loser = 1 - winner;
        let has_computer_won = self.current.computer == Some(winner);
        let is_duel = self.current.computer.is_none();
        let who = self.current.players[winner].index;
        let moment = arcade.ladder().as_ref().and_then(Moment::before);
        if !is_duel && !has_computer_won {
            let seat = &mut arcade.seats[winner];
            let next = seat.ladder.and_then(Ladder::next);
            seat.is_playing = next.is_some();
            seat.won.0 = self.fight.players[winner].score;
            seat.health = self.fight.players[winner].health;
            seat.ladder = next;
            if next.is_none() {
                arcade.champion = winner;
                arcade.tour.leave(winner, arcade.score(winner), false);
                return if self.current.survived.is_some() {
                    self.show_crowned(&[winner])
                } else {
                    self.show_ending(who, winner)
                };
            }
        }
        if self.current.survived.is_some() && !has_computer_won {
            // Nobody talks: the next one comes at once.
            let style = self.current.players[winner].style;
            arcade.wipe = Some(Wipe::new(program, style)?);
            arcade.follows = Some(Next::Match);
            arcade.champion = winner;
            return Ok(());
        }
        arcade.seats[loser].is_playing = false;
        if self.current.survived.is_some() {
            // They cannot go on.
            arcade.tour.leave(loser, arcade.score(loser), false);
            arcade.colors = scene::colors(program, &self.fight, &self.stage)?;
            arcade.screen = Some(Screen::Over(Over::new(program, arcade.look)?));
            return Ok(());
        }
        if is_duel {
            const MOST: u8 = 99;
            arcade.seats[loser].streak = 0;
            let seat = &mut arcade.seats[winner];
            seat.streak = (seat.streak + 1).min(MOST);
            seat.won.1 = seat.streak;
            arcade.tour.leave(loser, arcade.score(loser), true);
        }
        arcade.asked = has_computer_won.then_some(loser);
        arcade.champion = winner;
        let won = Won {
            character: self.current.players[winner],
            has_kick_colors: self.current.kicks[winner],
            is_computer: has_computer_won,
            streak: round.streaks[winner],
            asks: has_computer_won,
            has_beaten_player: is_duel,
            is_silent: !has_computer_won && moment.is_some_and(|one| one.is_silent(who)),
        };
        let quote = Quote::new(program, won, &mut arcade.remark, &mut self.fight.random)?;
        arcade.look = quote.look();
        arcade.screen = Some(Screen::Quote(quote));
        Ok(())
    }

    /// The story of a character ends, after having beaten who has lost the last fight.
    pub(super) fn show_ending(&mut self, who: u8, winner: usize) -> Result<(), DataError> {
        const MUSIC: u16 = 0xA0;
        let program = &self.set.program;
        let Some(arcade) = &mut self.arcade else { return Ok(()) };
        let beaten = Beaten::new(program, &self.fight, winner)?;
        let colors = scene::colors(program, &self.fight, &self.stage)?;
        let ending = Ending::new(program, who, beaten, self.stage.clone(), colors)?;
        arcade.wipe = None;
        arcade.screen = Some(Screen::Ending(ending.into()));
        self.sound.send(orders::STOP_ALL);
        self.sound.send(orders::track(MUSIC));
        Ok(())
    }

    /// Nobody is left in a secret mode.
    pub(super) fn show_crowned(&mut self, winners: &[usize]) -> Result<(), DataError> {
        let program = &self.set.program;
        let Some(arcade) = &mut self.arcade else { return Ok(()) };
        let winner = |side: &usize| {
            let contender = Contender {
                character: self.current.players[*side],
                has_kick_colors: self.current.kicks[*side],
                hides_style: false,
            };
            (contender, self.fight.players[*side].looks_right)
        };
        let winners: Vec<_> = winners.iter().map(winner).collect();
        let colors = scene::colors(program, &self.fight, &self.stage)?;
        let crowned = Crowned::new(program, &winners, self.stage.clone(), colors, arcade.look)?;
        arcade.wipe = None;
        arcade.screen = Some(Screen::Crowned(crowned.into()));
        Ok(())
    }

    /// Goes to the fight that comes after some of them, without the screens before it.
    pub(super) fn meet_opponent(&mut self, who: u8, beaten: usize) -> Result<bool, DataError> {
        let program = &self.set.program;
        let mut ladder = Some(Ladder::new(program, who, &mut self.fight.random)?);
        for _ in 0..beaten {
            ladder = ladder.and_then(Ladder::next);
        }
        let Some((arcade, ladder)) = self.arcade.as_mut().zip(ladder) else { return Ok(false) };
        let seat = &mut arcade.seats[0];
        seat.contender.character.index = who;
        (seat.is_playing, seat.is_told, seat.ladder) = (true, true, Some(ladder));
        self.open(Next::Match)?;
        self.open(Next::Fight)?;
        Ok(true)
    }

    /// The music of a fight (`0x3A30`): that of who has come to the other one.
    pub(super) fn arcade_music(&self) -> Result<Option<second::Order>, DataError> {
        let Some(arcade) = &self.arcade else { return Ok(None) };
        let program = &self.set.program;
        if self.current.survived.is_some() {
            return orders::survival_music(program).map(Some);
        }
        let owner = self.current.players[1 - arcade.champion];
        let place = arcade.ladder().map(|ladder| ladder.beaten());
        let last = match place {
            Some(place) => orders::last_music(program, place, self.current.stage, owner.index)?,
            None => None,
        };
        Ok(Some(match last {
            Some(last) => last,
            None => orders::music(program, owner)?,
        }))
    }

    /// The picture of a screen, or of what covers a fight. Nothing if there is only the fight.
    pub(super) fn paint_screen(
        &self,
        mut frame: Frame,
        canvas: &mut impl Canvas,
    ) -> Result<bool, DataError> {
        let program = &self.set.program;
        let Some(arcade) = &self.arcade else { return Ok(false) };
        let (fight, stage) = (&self.fight, &self.stage);
        let is_white = match &arcade.screen {
            Some(Screen::Versus(screen)) => screen.is_white(),
            Some(Screen::Quote(screen)) => screen.is_white(),
            Some(Screen::GoingOn(screen)) => screen.is_white(),
            _ => false,
        };
        let is_covered_white = arcade.wipe.as_ref().is_some_and(|one| one.tint() == Tint::White);
        if is_white || is_covered_white {
            for place in 0..frame.width * SCREEN.1 {
                canvas.put(place, [0xFF; 3]);
            }
            return Ok(true);
        }
        // Only a stage has ends that the view does not go beyond.
        let is_stage = !arcade.is_empty
            && matches!(
                &arcade.screen,
                None | Some(Screen::Quote(_) | Screen::GoingOn(_) | Screen::Over(_))
            );
        if !is_stage {
            frame.left = -((frame.width - SCREEN.0) as i32 / 2);
        }
        frame.is_only =
            matches!(&arcade.screen, Some(Screen::Title(_) | Screen::Logo(_) | Screen::Opening(_)));
        if let Some(Screen::Ending(ending)) = &arcade.screen {
            ending.paint(&self.set, frame, canvas)?;
            return Ok(true);
        }
        if let Some(Screen::Crowned(screen)) = &arcade.screen {
            screen.paint(&self.set, frame, canvas)?;
            return Ok(true);
        }
        if let Some(Screen::Opening(screen)) = &arcade.screen {
            screen.paint(&self.set, frame, canvas)?;
            return Ok(true);
        }
        let columns = frame.columns().unwrap_or(0);
        let is_wide = frame.columns().is_some();
        // How much farther from the middle what each side has goes then.
        let apart = if is_wide { (frame.width - SCREEN.0) as i16 / 2 } else { 0 };
        let fixed = |list: Vec<Object>| {
            if is_wide { scene::moved(scene::widened(list), columns) } else { list }
        };
        let mut colors = arcade.colors.clone();
        let over_stage = |lists: [Vec<Object>; 2]| {
            let [behind, front] = lists.map(fixed);
            let mut objects = scene::stage_list(program, stage, true)?;
            objects.extend(behind);
            objects.extend(scene::stage_list(program, stage, false)?);
            objects.extend(front);
            Ok::<_, DataError>(objects)
        };
        let mut own_wipe = None;
        let usual = (arcade.backdrop.seen(0x100, false), arcade.backdrop.order);
        let (mut objects, behind) = match &arcade.screen {
            None | Some(Screen::Ending(_) | Screen::Crowned(_) | Screen::Opening(_)) => {
                colors = scene::colors(program, fight, stage)?;
                let mut told = [Vec::new(), Vec::new()];
                if let Some(talk) = arcade.chat.as_ref().and_then(Chat::talk) {
                    talk.paint(program, &mut colors)?;
                    told = talk.lists(program, apart)?.map(|list| scene::moved(list, columns));
                }
                (scene::list_with(program, fight, stage, frame.columns(), told)?, None)
            }
            Some(Screen::Quote(screen)) => {
                colors = scene::colors(program, fight, stage)?;
                screen.paint(program, &mut colors)?;
                own_wipe = screen.wipe().filter(|_| is_wide);
                let others = tiles(&over_stage([Vec::new(), Vec::new()])?);
                let lists =
                    if is_wide { screen.words(program) } else { screen.lists(program, others) };
                (over_stage(lists?)?, None)
            }
            Some(Screen::GoingOn(screen)) => {
                screen.paint(program, &mut colors)?;
                (over_stage(screen.lists(program)?)?, None)
            }
            Some(Screen::Over(screen)) if arcade.is_empty => {
                screen.paint(program, &mut colors)?;
                (fixed(screen.list(program)?), Some(usual))
            }
            Some(Screen::Over(screen)) => {
                screen.paint(program, &mut colors)?;
                (over_stage([Vec::new(), screen.list(program)?])?, None)
            }
            Some(Screen::Title(screen)) => {
                screen.paint(program, &mut colors)?;
                (
                    screen.list(program)?,
                    Some((screen.backdrop().seen(0x100, false), screen.backdrop().order)),
                )
            }
            Some(Screen::Choose(screen)) => {
                screen.paint(program, &mut colors)?;
                (screen.sides(program, apart)?, Some(usual))
            }
            Some(Screen::Prologue(screen)) => {
                screen.paint(program, &mut colors)?;
                (fixed(screen.sides(program, apart)?), Some(usual))
            }
            Some(Screen::Map(screen)) => {
                screen.paint(program, &mut colors)?;
                let (height, is_other) = arcade.map_before[0];
                let map = &arcade.map_backdrop;
                (fixed(screen.list(program)?), Some((map.seen(height, is_other), map.order)))
            }
            Some(Screen::Versus(screen)) => {
                screen.paint(program, &mut colors)?;
                own_wipe = screen.wipe().filter(|_| is_wide);
                let list =
                    if is_wide { screen.sides(program, apart) } else { screen.list(program) };
                (fixed(list?), Some(usual))
            }
            Some(Screen::Logo(screen)) => {
                screen.paint(program, &mut colors)?;
                let behind = (screen.backdrop().seen(0x100, false), screen.backdrop().order);
                (Vec::new(), Some(behind))
            }
            Some(Screen::Ranking(screen)) => {
                screen.paint(program, &mut colors)?;
                (fixed(screen.list(program, apart)?), Some(screen.seen()))
            }
        };
        let mut over = Vec::new();
        if let Some(wipe) = &arcade.wipe {
            if is_wide {
                over = wipe.list(program, 0)?;
            } else {
                objects.extend(wipe.list(program, tiles(&objects))?);
            }
            wipe.paint(program, &mut colors)?;
        } else if let Some(wipe) = own_wipe {
            over = wipe.list(program, 0)?;
        }
        objects.extend(scene::moved(arcade.asks(program)?, columns));
        match behind {
            None => {
                let is_seen = arcade.screen.is_none();
                let cover = fight.cover().filter(|_| is_seen);
                let objects = [&objects[..], &over[..]];
                scene::paint(&self.set, (stage, cover), objects, colors, frame, canvas)?;
            }
            Some((layers, order)) => {
                Picture { layers, order, objects: &objects, colors: &colors }.paint(
                    &self.set.graphics,
                    frame,
                    &over,
                    canvas,
                );
            }
        }
        Ok(true)
    }
}

/// What a player has pressed, as the machine has it.
fn pad(inputs: u16) -> u16 {
    inputs & PAD
}

impl Bout {
    /// Its stage, before a round.
    pub(super) fn stage_mode(&self) -> Mode {
        if self.computer.is_some() { Mode::Alone } else { Mode::Versus }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        alpha::{fight::Phase, game::Match},
        game::{SECOND_PLAYER, View},
        smooth::{Smoother, Smoothing},
    };
    extern crate std;

    const BUTTON: u32 = input::LOW_PUNCH as u32;
    const START: u32 = input::START as u32;

    fn game() -> Game {
        let read = |path| std::fs::read(path).unwrap();
        let data = read(env!("FIGHTNOW_ALPHA_ROM_PATH"));
        let keys = [read(env!("FIGHTNOW_ALPHA_KEY_PATH"))];
        let set = AlphaSet::from_zip_with(&data, &keys).unwrap_or_else(|e| panic!("{e}"));
        Game::new(set, Match::arcade(3), 1).unwrap()
    }

    fn screen(game: &Game) -> &'static str {
        match &game.arcade.as_ref().unwrap().screen {
            None => "fight",
            Some(Screen::Title(_)) => "title",
            Some(Screen::Choose(_)) => "choose",
            Some(Screen::Prologue(_)) => "prologue",
            Some(Screen::Map(_)) => "map",
            Some(Screen::Versus(_)) => "versus",
            Some(Screen::Quote(_)) => "quote",
            Some(Screen::GoingOn(_)) => "going on",
            Some(Screen::Over(_)) => "over",
            Some(Screen::Ending(_)) => "ending",
            Some(Screen::Crowned(_)) => "crowned",
            Some(Screen::Logo(_)) => "logo",
            Some(Screen::Opening(_)) => "opening",
            Some(Screen::Ranking(_)) => "ranking",
        }
    }

    fn plays(game: &Game) -> [bool; 2] {
        game.arcade.as_ref().unwrap().seats.map(|one| one.is_playing)
    }

    /// Goes on until another screen comes, with some buttons pressed now and then. Every picture is drawn.
    fn go_on(game: &mut Game, buttons: u32) -> &'static str {
        let now = screen(game);
        let mut pictures = 0;
        while screen(game) == now {
            assert!(pictures < 5000, "{now} does not end");
            game.step(if pictures % 20 == 10 { buttons } else { 0 }).unwrap();
            if pictures % 32 == 0 {
                draw(game, View::Wide);
            }
            pictures += 1;
        }
        screen(game)
    }

    /// The screens until a fight.
    fn come(game: &mut Game, buttons: u32) -> Vec<&'static str> {
        let mut all = Vec::new();
        while all.last() != Some(&"fight") {
            all.push(go_on(game, buttons));
        }
        // It is uncovered.
        while game.arcade.as_ref().unwrap().wipe.is_some() {
            game.step(0).unwrap();
        }
        all
    }

    /// Somebody wins the match, because they have more health when the time is over.
    /// Says what they have talked about.
    fn win(game: &mut Game, side: usize) -> Vec<Moment> {
        const LONGEST: u32 = 12_000;
        let mut pictures = 0;
        let mut told = Vec::new();
        while screen(game) == "fight" {
            assert!(pictures < LONGEST, "the fight does not end: {:?}", game.fight.round);
            if game.fight.round.phase == Phase::Fight {
                game.fight.players[1 - side].health = 1;
                (game.fight.round.time, game.fight.round.ticks) = (0, 1);
            }
            game.step(0).unwrap();
            pictures += 1;
            let chat =
                game.arcade.as_ref().unwrap().chat.as_ref().filter(|one| one.talk().is_some());
            if let Some(chat) = chat {
                if told.last() != Some(&chat.moment()) {
                    told.push(chat.moment());
                }
                assert_ne!(game.fight.round.phase, Phase::Fight);
                if pictures % 32 == 0 {
                    draw(game, View::Wide);
                }
            }
        }
        told
    }

    #[test]
    #[cfg_attr(
        not(all(has_alpha, has_alpha_key)),
        ignore = "needs the user's ROM set in roms/sfa3.zip"
    )]
    fn the_second_player_beats_everybody() {
        let mut game = game();
        assert!(game.waits_for_start() && !game.is_invited(0) && game.ladder().is_none());
        let pressed = (START | BUTTON) << SECOND_PLAYER;
        assert_eq!(go_on(&mut game, pressed), "choose");
        assert_eq!((plays(&game), game.waits_for_start()), ([false, true], false));
        assert!(game.is_invited(0) && !game.is_invited(1));
        assert_eq!(
            come(&mut game, BUTTON << SECOND_PLAYER),
            ["prologue", "map", "versus", "fight"]
        );
        for beaten in 0..10 {
            assert_eq!(game.current.computer, Some(0));
            assert_eq!(game.ladder().unwrap().beaten(), beaten);
            let told = win(&mut game, 1);
            let expected: &[Moment] = match beaten {
                4 => &[Moment::Fifth, Moment::AfterFifth],
                8 => &[Moment::Ninth, Moment::AfterNinth],
                9 => &[Moment::Last],
                _ => &[],
            };
            assert_eq!(told, expected);
            if beaten == 9 {
                break;
            }
            assert_eq!(screen(&game), "quote");
            let way = come(&mut game, BUTTON << SECOND_PLAYER);
            assert_eq!(way.last_chunk(), Some(&["versus", "fight"]), "{beaten}");
            assert!(way.len() == 3 || game.ladder().unwrap().is_special());
            assert_eq!(game.fight.round.streaks, [0, beaten as u8 + 1]);
        }
        // Their story ends, and it all starts again.
        assert_eq!(screen(&game), "ending");
        assert!(!game.is_invited(0) && !game.waits_for_start());
        // Meanwhile they write their name.
        let name = |game: &Game| game.arcade.as_ref().unwrap().tour.leaving[1].clone();
        assert!(name(&game).is_some());
        assert_eq!(go_on(&mut game, 0), "over");
        assert_eq!(go_on(&mut game, 0), "ranking");
        assert_eq!((plays(&game), name(&game)), ([false; 2], None));
        assert_eq!(go_on(&mut game, 0), "logo");
    }

    #[test]
    #[cfg_attr(
        not(all(has_alpha, has_alpha_key)),
        ignore = "needs the user's ROM set in roms/sfa3.zip"
    )]
    fn who_loses_goes_on_or_not() {
        let mut game = game();
        go_on(&mut game, START);
        come(&mut game, BUTTON);
        win(&mut game, 0);
        come(&mut game, BUTTON);
        win(&mut game, 1);
        assert!(game.waits_for_start());
        assert_eq!(go_on(&mut game, BUTTON), "going on");
        assert_eq!(go_on(&mut game, START), "choose");
        come(&mut game, BUTTON);
        assert_eq!(game.ladder().unwrap().beaten(), 1);
        assert_eq!(game.fight.players[0].score, 1);
        win(&mut game, 1);
        assert_eq!(go_on(&mut game, BUTTON), "going on");
        assert_eq!(go_on(&mut game, 0), "over");
        assert_eq!(go_on(&mut game, 0), "ranking");
        assert_eq!((plays(&game), game.waits_for_start()), ([false; 2], true));
        // Somebody can start whatever is seen.
        assert_eq!(go_on(&mut game, START), "choose");
        assert_eq!((plays(&game), game.waits_for_start()), ([true, false], false));
    }

    #[test]
    #[cfg_attr(
        not(all(has_alpha, has_alpha_key)),
        ignore = "needs the user's ROM set in roms/sfa3.zip"
    )]
    fn when_nobody_plays_it_goes_on_and_on() {
        let mut game = game();
        let mut seen = Vec::new();
        for _ in 0..13 {
            if screen(&game) == "fight" {
                assert!(game.is_demo() && game.waits_for_start() && !game.is_invited(0));
            }
            seen.push(screen(&game));
            go_on(&mut game, BUTTON);
        }
        let expected = [
            "title", "fight", "ranking", "logo", "opening", "fight", "ranking", "logo", "opening",
            "fight", "ranking", "logo", "opening",
        ];
        assert_eq!(seen, expected);
    }

    #[test]
    #[cfg_attr(
        not(all(has_alpha, has_alpha_key)),
        ignore = "needs the user's ROM set in roms/sfa3.zip"
    )]
    fn somebody_comes_in_the_middle_and_takes_the_place() {
        let mut game = game();
        let both = BUTTON | BUTTON << SECOND_PLAYER;
        go_on(&mut game, START);
        come(&mut game, BUTTON);
        assert!(game.is_invited(1));
        assert_eq!(go_on(&mut game, START << SECOND_PLAYER), "choose");
        assert_eq!(plays(&game), [true; 2]);
        assert_eq!(come(&mut game, both), ["versus", "fight"]);
        assert_eq!((game.current.computer, game.ladder().is_none()), (None, true));
        win(&mut game, 1);
        assert_eq!((plays(&game), game.waits_for_start()), ([false, true], false));
        assert_eq!(come(&mut game, both), ["prologue", "map", "versus", "fight"]);
        assert_eq!((game.current.computer, game.ladder().unwrap().beaten()), (Some(0), 0));
        // The other one comes back, and starts again from nothing.
        assert_eq!(go_on(&mut game, START), "choose");
        assert_eq!(come(&mut game, both), ["versus", "fight"]);
        assert_eq!(plays(&game), [true; 2]);
    }

    fn draw(game: &Game, view: View) -> Vec<u32> {
        let (width, height) = view.size();
        let mut picture = std::vec![0; 4 * width * height];
        game.draw_smooth(view, Smoothing::Off, &mut Smoother::default(), &mut picture).unwrap();
        picture.as_chunks::<4>().0.iter().map(|dot| u32::from_be_bytes(*dot)).collect()
    }

    /// Whether the middle of the wide view is what the original shows, and whether each side has more than one color.
    fn compare_views(game: &Game) -> (bool, [bool; 2]) {
        const WIDE: usize = 512;
        const SIDE: usize = (WIDE - SCREEN.0) / 2;
        let wide = draw(game, View::Wide);
        let has = |from: usize| {
            let mut dots = wide.chunks_exact(WIDE).flat_map(|line| &line[from..][..SIDE]);
            let first = dots.next().unwrap();
            dots.any(|dot| dot != first)
        };
        let middle: Vec<_> =
            wide.chunks_exact(WIDE).flat_map(|line| line[SIDE..][..SCREEN.0].to_vec()).collect();
        (middle == draw(game, View::Original), [has(0), has(WIDE - SIDE)])
    }

    #[test]
    #[cfg_attr(
        not(all(has_alpha, has_alpha_key)),
        ignore = "needs the user's ROM set in roms/sfa3.zip"
    )]
    fn the_wide_view_has_more_at_the_sides() {
        let mut game = game();
        // The title is only a drawing on a plain color.
        assert_eq!(compare_views(&game), (true, [false; 2]));
        while screen(&game) != "fight" {
            go_on(&mut game, START | BUTTON);
            // Until something covers it, or it is seen.
            for _ in 0..64 {
                game.step(0).unwrap();
            }
            assert_eq!(compare_views(&game).1, [true; 2], "{}", screen(&game));
        }
        while game.fight.round.phase != Phase::Fight || game.arcade.as_ref().unwrap().wipe.is_some()
        {
            game.step(0).unwrap();
        }
        while !game.fight.signs.is_empty() {
            game.step(0).unwrap();
        }
        assert_eq!(scene::wide_left(&game.fight), -64);
        assert_eq!(compare_views(&game), (true, [true; 2]));
    }
}
