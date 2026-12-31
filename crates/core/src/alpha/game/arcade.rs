//! The game of the arcade: the screens around the fights of *Street Fighter Alpha 3*, and who plays.

use super::{
    Bout, Friend, Game,
    attract::{Tour, all_buttons},
    chat::Chat,
};
use crate::{
    DataError,
    alpha::{
        AlphaSet,
        character::{Character, Style, byte},
        fight::{HEALTH, Winner},
        ladder::{Ladder, Way},
        picture::{Frame, Picture},
        records::Records,
        scene,
        screens::{
            Backdrop, Beaten, Choose, Contender, Crowned, Ending, Enters, GoingOn, Leaving, Logo,
            Map, Moment, Opening, Over, Prologue, Quote, Ranking, Route, STARTS, SURVIVES, Score,
            Tint, Title, Versus, Whose, Wipe, Won, announce, put_plain_colors, starts, tiles,
            words,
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
    /// Their next opponent is the last one.
    is_straight: bool,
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
    /// Who has just lost, and can go on. If two fought together, it can be both of them.
    asked: [bool; 2],
    /// Two fight together against each opponent in all of the game, even if there is only a person (`$168`).
    is_together: bool,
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
            is_straight: false,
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
            asked: [false; 2],
            is_together: false,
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

    /// Whose opponents they are: who plays alone, or the first one of two friends.
    fn leader(&self) -> Option<usize> {
        match self.lone_player() {
            None if self.is_together && self.seats[0].is_playing => Some(0),
            alone => alone,
        }
    }

    /// The opponents of who plays alone, or with a friend.
    pub(super) fn ladder(&self) -> Option<Ladder> {
        self.leader().and_then(|side| self.seats[side].ladder)
    }

    /// Some of those who have just lost can go on.
    fn asks_somebody(&self) -> bool {
        self.asked != [false; 2]
    }

    /// Those who have lost do not go on.
    fn leave_asked(&mut self) {
        let asked = core::mem::take(&mut self.asked);
        for player in (0..2).filter(|side| asked[*side]) {
            self.tour.leave(player, self.score(player), false);
        }
    }

    /// How who covers a screen to show the next one fights (`0x337B6`).
    fn wipe_style(&self) -> Style {
        match self.ladder().filter(|_| self.is_together) {
            Some(ladder) => ladder.opponent().1,
            None => self.seats[self.champion].contender.character.style,
        }
    }

    pub(super) fn waits_for_start(&self) -> bool {
        match &self.screen {
            Some(Screen::Title(title)) => !title.is_leaving(),
            Some(Screen::GoingOn(_)) => true,
            Some(Screen::Quote(_)) => self.asks_somebody(),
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
            Some(Screen::Quote(_)) => !self.asks_somebody(),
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
        let secret = Secret::of(pad(self.held[player])).filter(|_| !self.is_together);
        let goes_on = core::mem::take(&mut self.asked[player]);
        if !goes_on {
            self.asked = [false; 2];
        }
        if self.tour.leaving[player].take().is_none() && !goes_on {
            self.seats[player] = Seat::new(player);
        }
        self.seats[player].is_playing = true;
        self.seats[player].secret = secret;
        self.chat = None;
    }

    /// Somebody starts while nobody plays. If they hold the three kicks, two fight together in all of the game (`0x8F1E`).
    pub(super) fn start(&mut self, starts: [bool; 2]) {
        self.is_together =
            (0..2).any(|side| starts[side] && Secret::is_together(pad(self.held[side])));
        // Nothing is left of the game before.
        self.seats = [0, 1].map(Seat::new);
        for player in (0..2).filter(|side| starts[*side]) {
            self.sit(player);
        }
    }

    /// Somebody has chosen. With another character than before, everybody comes again and all of it is told again (`0x1E77C`).
    fn take_choices(
        &mut self,
        program: &Memory,
        chosen: [Option<Contender>; 2],
    ) -> Result<(), DataError> {
        for (seat, chosen) in self.seats.iter_mut().zip(chosen) {
            let Some(chosen) = chosen else { continue };
            if seat.contender.character.index != chosen.character.index {
                (seat.is_told, seat.talks) = (false, 0);
                // One of two friends still knows who has been beaten.
                seat.ladder = match seat.ladder.filter(|_| !self.is_together) {
                    Some(ladder) => Some(ladder.with(program, chosen.character.index)?),
                    None => None,
                };
            }
            seat.contender = chosen;
        }
        Ok(())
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
        if self.is_together {
            screen.share_style();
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
                let is_back = arcade.asked[player];
                arcade.sit(player);
                arcade.take_choices(program, chosen)?;
                arcade.choose([true; 2], false);
                if is_back {
                    self.go_on(player)?;
                }
            } else {
                const MUSIC: u16 = 3;
                let style = arcade.wipe_style();
                arcade.joining = Some(player);
                arcade.wipe = Some(Wipe::new(program, style)?);
                self.sound.send(orders::STOP_MUSIC);
                self.sound.send(orders::track(MUSIC));
            }
        }

        let program = &self.set.program;
        let Some(arcade) = &mut self.arcade else { return Ok(false) };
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
                if starts != [false; 2] {
                    arcade.start(starts);
                }
                next = if is_over { Some(Next::Choose) } else { is_ignored.then_some(Next::Demo) };
            }
            Some(Screen::Choose(screen)) => {
                screen.step(program, pads, random)?;
                says.extend(screen.take_orders());
                if screen.is_over() {
                    arcade.speed = screen.speed();
                    let chosen = screen.chosen();
                    arcade.leave_asked();
                    arcade.take_choices(program, chosen)?;
                    for (seat, held) in arcade.seats.iter_mut().zip(inputs.map(all_buttons)) {
                        let can_skip = seat.is_playing && seat.secret != Some(Secret::Survival);
                        if can_skip && !arcade.is_together && Secret::is_straight(held) {
                            (seat.is_told, seat.talks, seat.is_straight) = (true, 0xFF, true);
                        }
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
                let is_pressed =
                    is_pressed || (0..2).any(|side| arcade.asked[side] && are_pressed[side]);
                screen.step(program, is_pressed, random)?;
                says.extend(screen.take_orders());
                if screen.is_over() {
                    arcade.wipe = screen.wipe().cloned();
                    next = Some(if arcade.asks_somebody() {
                        Next::GoingOn
                    } else if arcade.seats.iter().any(|seat| seat.is_playing) {
                        Next::Match
                    } else {
                        Next::Leave
                    });
                }
            }
            Some(Screen::GoingOn(screen)) => {
                let is_pressed = (0..2).any(|side| arcade.asked[side] && are_pressed[side]);
                screen.step(program, is_pressed)?;
                says.extend(screen.take_orders());
                if screen.is_over() {
                    arcade.leave_asked();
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
            && arcade.asks_somebody();
        if let Some(player) = (0..2).find(|side| is_asked && starts[*side]) {
            let is_back = arcade.asked[player];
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
                if arcade.is_together {
                    return self.meet_together();
                }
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
                        friend: None,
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
                    Some(ladder) => ladder,
                    None if seat.secret == Some(Secret::Survival) => {
                        Ladder::survival(program, random)?
                    }
                    None => Ladder::new(program, index, random)?,
                };
                let is_straight = core::mem::take(&mut seat.is_straight);
                let ladder = if is_straight { ladder.to_last() } else { ladder };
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
                    friend: None,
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
                let Some((side, ladder)) = arcade.leader().zip(arcade.ladder()) else {
                    return self.open(Next::Versus);
                };
                if ladder.is_special() {
                    return self.open(Next::Versus);
                }
                let route = Route {
                    player: arcade.seats[side].contender,
                    // The first one of both is the one of the first side.
                    friend: self.current.friend.map(|one| (one.contender(), side == 1)),
                    side: side as u8,
                    look: arcade.look,
                    opponents: ladder.opponents(),
                    beaten: ladder.beaten() as u8,
                    stages: [ladder.stage(), arcade.last_stage],
                };
                // After what somebody has said the announcer talks again, if they are not still talking (`0x1ECE4`).
                const TALKS: u16 = 0x11;
                if arcade.wipe.is_some() && self.sound.read_shared(TALKS) == 0 {
                    self.sound.send(announce(&mut arcade.remark, &mut self.fight.random));
                }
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
                let friend = self.current.friend.map(Friend::contender);
                let friend = self.current.computer.map(|side| 1 - side).zip(friend);
                let look = arcade.look;
                let mut screen =
                    Versus::new(program, contenders, friend, arcade.champion, way, look)?;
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
                let winner = self.current.computer.unwrap_or(0);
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
                arcade.asked = [false; 2];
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
        if self.current.friend.is_some() {
            return self.end_together(self.current.computer != Some(winner));
        }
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
        arcade.asked = [0, 1].map(|side| has_computer_won && side == loser);
        arcade.champion = winner;
        let won = Won {
            character: self.current.players[winner],
            has_kick_colors: self.current.kicks[winner],
            is_computer: has_computer_won,
            streak: round.streaks[winner],
            asks: has_computer_won,
            has_beaten_player: is_duel,
            is_silent: !has_computer_won && moment.is_some_and(|one| one.is_silent(who)),
            next: None,
        };
        let quote = Quote::new(program, won, &mut arcade.remark, &mut self.fight.random)?;
        arcade.look = quote.look();
        arcade.screen = Some(Screen::Quote(quote));
        Ok(())
    }

    /// The next opponent of two who fight together (`0xB94C`).
    fn meet_together(&mut self) -> Result<(), DataError> {
        /// With whom the computer goes with each character. The second half is the same.
        const FRIENDS: u32 = Memory::encrypted(0xBA26);
        let program = &self.set.program;
        let Some(arcade) = &mut self.arcade else { return Ok(()) };
        let Some(side) = arcade.leader() else { return Ok(()) };
        // Both know who has been beaten, also the one that the computer moves (`$540`, `$940`).
        let ladder = match arcade.seats[side].ladder.or(arcade.seats[1 - side].ladder) {
            Some(ladder) => ladder,
            None => Ladder::together(program)?,
        };
        arcade.seats.iter_mut().for_each(|seat| seat.ladder = Some(ladder));
        arcade.champion = side;
        let own = arcade.seats[side].contender;
        let other = arcade.seats[1 - side];
        let friend = if other.is_playing {
            let Contender { character, has_kick_colors, .. } = other.contender;
            let character = Character { style: own.character.style, ..character };
            Friend { character, has_kick_colors, is_person: true }
        } else {
            let half = u32::from(self.fight.random.roll() & 0x20);
            let index = byte(program, FRIENDS + half + u32::from(own.character.index))?;
            let character = Character { index, ..own.character };
            Friend { character, has_kick_colors: false, is_person: false }
        };
        let (index, style) = ladder.opponent();
        let opponent = Character { index, style, is_bare: false };
        // The opponent does not have the colors of any of them (`0x93DC`), who go by their number.
        let mut friends =
            [(own.character, own.has_kick_colors), (friend.character, friend.has_kick_colors)];
        if side == 1 {
            friends.swap(0, 1);
        }
        let mut has_kick_colors = friends[0] == (opponent, false);
        has_kick_colors |= friends[1] == (opponent, has_kick_colors);
        let mut players = [own.character; 2];
        players[1 - side] = opponent;
        let mut kicks = [own.has_kick_colors; 2];
        kicks[1 - side] = has_kick_colors;
        self.current = Bout {
            players,
            partner: None,
            friend: Some(friend),
            kicks,
            secrets: [None; 2],
            stage: ladder.stage(),
            computer: Some(1 - side),
            is_special: false,
            survived: None,
        };
        self.open(Next::Map)
    }

    /// The same as [`end_bout`](Self::end_bout) for two who fight together. Who gave the last blow talks (`0x9DA6`).
    fn end_together(&mut self, have_won: bool) -> Result<(), DataError> {
        let program = &self.set.program;
        let Some(arcade) = &mut self.arcade else { return Ok(()) };
        let Some((foe, friend)) = self.current.computer.zip(self.current.friend) else {
            return Ok(());
        };
        let side = 1 - foe;
        let play = arcade.seats.map(|one| one.is_playing);
        if have_won {
            let next = arcade.ladder().and_then(Ladder::next);
            if !friend.is_person {
                arcade.seats[side].won.0 = self.fight.players[side].score;
            }
            arcade.champion = side;
            arcade.seats.iter_mut().for_each(|seat| seat.ladder = next);
            for player in (0..2).filter(|side| play[*side]) {
                if next.is_none() {
                    arcade.seats[player].is_playing = false;
                    arcade.tour.leave(player, arcade.score(player), false);
                }
            }
            if next.is_none() {
                return self.show_crowned(&[0, 1]);
            }
        } else {
            arcade.champion = foe;
            arcade.seats.iter_mut().for_each(|seat| seat.is_playing = false);
            arcade.asked = play;
        }
        let talks = usize::from(self.fight.players.decided_by & 1);
        let who = if !have_won {
            Contender {
                character: self.current.players[foe],
                has_kick_colors: self.current.kicks[foe],
                hides_style: false,
            }
        } else if talks == side {
            Contender {
                character: self.current.players[side],
                has_kick_colors: self.current.kicks[side],
                hides_style: false,
            }
        } else {
            friend.contender()
        };
        let won = Won {
            character: who.character,
            has_kick_colors: who.has_kick_colors,
            is_computer: !have_won || talks != side && !friend.is_person,
            streak: 0,
            asks: !have_won,
            has_beaten_player: false,
            is_silent: false,
            next: arcade.ladder().map(|ladder| ladder.opponent().1),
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
        let leader = self.current.computer.map(|side| 1 - side);
        let friend = self.current.friend.zip(self.fight.players.third.as_ref());
        let winner = |side: &usize| {
            if let Some((friend, third)) = friend.filter(|_| leader != Some(*side)) {
                return (friend.contender(), third.looks_right);
            }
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
        let side = 1 - arcade.champion;
        let owner = self.current.players[side];
        // The last one that the computer moves has his own (`0x3A64`).
        const BISON: u8 = 10;
        if self.current.computer == Some(side) && owner.index == BISON {
            return orders::bison_music(program).map(Some);
        }
        // In the survival, everybody has their own (`0x3A6E`).
        let place = arcade.ladder().filter(|_| self.current.survived.is_none());
        let place = place.map(|ladder| ladder.beaten());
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
            None => fight.white.is_seen(),
            _ => false,
        };
        let is_covered_white = arcade.wipe.as_ref().is_some_and(|one| one.tint() == Tint::White);
        if is_white || is_covered_white {
            super::paint_white(frame, canvas);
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
            let own = |is_behind| {
                let mut objects = scene::stage_list(program, stage, is_behind)?;
                if is_wide {
                    objects.extend(scene::beside(program, stage, is_behind)?);
                }
                Ok::<_, DataError>(objects)
            };
            let mut objects = own(true)?;
            objects.extend(behind);
            objects.extend(own(false)?);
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
                scene::paint(&self.set, (stage, cover, None), objects, colors, frame, canvas)?;
            }
            Some((layers, order)) => {
                Picture {
                    layers,
                    order,
                    objects: &objects,
                    colors: &colors,
                    room: None,
                    beside: None,
                }
                .paint(&self.set.graphics, frame, &over, canvas);
            }
        }
        Ok(true)
    }
}

/// What a player has pressed, as the machine has it: the punches from `0x100`, and the kicks from `0x1000` (`$11A`).
pub(super) fn pad(inputs: u16) -> u16 {
    inputs & input::DIRECTIONS | (inputs & input::ATTACKS) << 4
}

impl Friend {
    fn contender(self) -> Contender {
        let Self { character, has_kick_colors, .. } = self;
        Contender { character, has_kick_colors, hides_style: false }
    }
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

    #[test]
    fn the_screens_have_the_buttons_of_the_machine() {
        assert_eq!(pad(input::RIGHT | input::LOW_PUNCH | input::HIGH_PUNCH), 0x0501);
        assert_eq!(pad(input::LOW_KICK | input::HIGH_KICK), 0x5000);
        assert_eq!(pad(input::START), 0);
        assert_eq!(all_buttons(input::START | input::MIDDLE_KICK), 0xA000);
    }

    #[test]
    #[cfg_attr(
        not(all(has_alpha, has_alpha_key)),
        ignore = "needs the user's ROM set in roms/sfa3.zip"
    )]
    fn some_buttons_at_the_end_of_the_choice_go_straight_to_the_last_one() {
        let mut game = game();
        go_on(&mut game, START);
        // They choose, and then hold them until they are taken.
        let held = START | (input::LOW_PUNCH | input::HIGH_PUNCH | input::MIDDLE_KICK) as u32;
        let mut pictures = 0;
        while screen(&game) == "choose" {
            let is_done = pictures > 1200;
            game.step(if is_done { held } else { 0 }).unwrap();
            pictures += 1;
        }
        assert_eq!(come(&mut game, BUTTON).last(), Some(&"fight"));
        let ladder = game.ladder().unwrap();
        assert!(ladder.is_last() && ladder.beaten() == 9);
        assert_eq!(win(&mut game, 0), []);
        assert_eq!(screen(&game), "ending");
    }

    #[test]
    #[cfg_attr(
        not(all(has_alpha, has_alpha_key)),
        ignore = "needs the user's ROM set in roms/sfa3.zip"
    )]
    fn the_announcer_talks_again_on_the_map_if_they_have_ended() {
        let mut game = game();
        go_on(&mut game, START);
        come(&mut game, BUTTON);
        let remark = |game: &Game| game.arcade.as_ref().unwrap().remark;
        let is_talking = |game: &Game| game.sound.read_shared(0x11) != 0;
        let (mut again, mut not) = (0, 0);
        for _ in 0..6 {
            win(&mut game, 0);
            assert_eq!(screen(&game), "quote");
            let first = remark(&game);
            let mut has_talked = false;
            for _ in 0..30 {
                game.step(0).unwrap();
                has_talked |= is_talking(&game);
            }
            // That one starts with a long silence.
            assert!(has_talked || first == 13, "{first}");
            let mut was_talking = false;
            while screen(&game) == "quote" {
                was_talking = is_talking(&game);
                game.step(if remark(&game) % 2 == 0 { BUTTON } else { 0 }).unwrap();
            }
            if screen(&game) == "map" {
                assert_eq!(remark(&game) == first, was_talking);
                *(if was_talking { &mut not } else { &mut again }) += 1;
            }
            come(&mut game, BUTTON);
        }
        assert!(again + not > 3, "{again} {not}");
    }

    const KICKS: u32 = (input::LOW_KICK | input::MIDDLE_KICK | input::HIGH_KICK) as u32;

    #[test]
    #[cfg_attr(
        not(all(has_alpha, has_alpha_key)),
        ignore = "needs the user's ROM set in roms/sfa3.zip"
    )]
    fn with_another_character_everybody_comes_again() {
        let mut game = game();
        go_on(&mut game, START);
        come(&mut game, BUTTON);
        win(&mut game, 0);
        come(&mut game, BUTTON);
        let before = game.ladder().unwrap();
        win(&mut game, 1);
        go_on(&mut game, BUTTON);
        go_on(&mut game, START);
        // They go to somebody else before they choose.
        for picture in 0..40 {
            game.step(if picture == 20 { input::RIGHT as u32 } else { 0 }).unwrap();
        }
        assert_eq!(come(&mut game, BUTTON)[0], "prologue");
        let after = game.ladder().unwrap();
        assert_eq!((before.beaten(), after.beaten()), (1, 0));
        assert_ne!(before.opponents(), after.opponents());
    }

    #[test]
    #[cfg_attr(
        not(all(has_alpha, has_alpha_key)),
        ignore = "needs the user's ROM set in roms/sfa3.zip"
    )]
    fn one_goes_with_the_computer_against_each_of_six() {
        for side in 0..2 {
            let mut game = game();
            assert_eq!(go_on(&mut game, (START | KICKS) << (SECOND_PLAYER * side)), "choose");
            let button = BUTTON << (SECOND_PLAYER * side);
            assert_eq!(come(&mut game, button), ["map", "versus", "fight"], "{side}");
            for beaten in 0..6 {
                let (lead, foe) = (side as usize, 1 - side as usize);
                assert_eq!(game.current.computer, Some(foe));
                assert_eq!(game.ladder().unwrap().beaten(), beaten);
                assert!(game.is_invited(foe));
                let friend = game.current.friend.unwrap();
                assert!(!friend.is_person);
                assert_eq!(friend.character.style, game.current.players[lead].style);
                let players = &game.fight.players;
                let third = players.third.as_ref().unwrap();
                assert!(third.computer().is_some() && players[lead].computer().is_none());
                assert_eq!((players[foe].level(), third.level()), (0x1F, 0x1F));
                assert_eq!(win(&mut game, lead), []);
                if beaten < 5 {
                    assert_eq!(screen(&game), "quote");
                    assert_eq!(come(&mut game, button), ["map", "versus", "fight"]);
                }
            }
            assert_eq!(screen(&game), "crowned");
            assert_eq!(plays(&game), [false; 2]);
            assert_eq!(go_on(&mut game, 0), "over");
        }
    }

    #[test]
    #[cfg_attr(
        not(all(has_alpha, has_alpha_key)),
        ignore = "needs the user's ROM set in roms/sfa3.zip"
    )]
    fn two_people_fight_together_and_go_on_or_not() {
        let mut game = game();
        let both = BUTTON | BUTTON << SECOND_PLAYER;
        assert_eq!(go_on(&mut game, START | KICKS | START << SECOND_PLAYER), "choose");
        assert_eq!(plays(&game), [true; 2]);
        assert_eq!(come(&mut game, both), ["map", "versus", "fight"]);
        assert_eq!((game.current.computer, plays(&game)), (Some(1), [true; 2]));
        let friend = game.current.friend.unwrap();
        assert!(friend.is_person);
        // Both fight in the way that one of them has chosen.
        assert_eq!(friend.character.style, game.current.players[0].style);
        assert!(!game.is_invited(1));
        let third = |game: &Game| game.fight.players.third.as_ref().unwrap().x;
        // The second one moves the third one.
        while game.fight.round.phase != Phase::Fight {
            game.step(0).unwrap();
        }
        let before = third(&game);
        for _ in 0..60 {
            game.step((input::LEFT as u32) << SECOND_PLAYER).unwrap();
        }
        assert_ne!(third(&game), before);
        win(&mut game, 0);
        // Nobody gets points when there are two people.
        assert_eq!(game.fight.players[0].score, 0);
        come(&mut game, both);
        assert_eq!(game.ladder().unwrap().beaten(), 1);
        // Both of them are asked, and only the second one goes on.
        lose_together(&mut game);
        assert_eq!((plays(&game), game.arcade.as_ref().unwrap().asked), ([false; 2], [true; 2]));
        assert_eq!(go_on(&mut game, BUTTON), "going on");
        assert_eq!(go_on(&mut game, START << SECOND_PLAYER), "choose");
        assert_eq!(plays(&game), [false, true]);
        assert_eq!(come(&mut game, BUTTON << SECOND_PLAYER), ["map", "versus", "fight"]);
        assert_eq!((game.current.computer, game.ladder().unwrap().beaten()), (Some(0), 1));
        assert!(!game.current.friend.unwrap().is_person);
        // Somebody comes in the middle, to the same side.
        assert_eq!(go_on(&mut game, START), "choose");
        assert_eq!(come(&mut game, both), ["map", "versus", "fight"]);
        assert_eq!((plays(&game), game.ladder().unwrap().beaten()), ([true; 2], 1));
        lose_together(&mut game);
        assert_eq!(go_on(&mut game, BUTTON), "going on");
        assert_eq!(go_on(&mut game, 0), "over");
        // The next game is a usual one.
        go_on(&mut game, 0);
        go_on(&mut game, START);
        come(&mut game, BUTTON);
        assert!(game.current.friend.is_none());
        assert_eq!(game.ladder().unwrap().way(), Way::Story);
    }

    /// The opponent wins because both of the others have less health when the time is over.
    fn lose_together(game: &mut Game) {
        let mut pictures = 0;
        while screen(game) == "fight" {
            assert!(pictures < 12_000, "the fight does not end: {:?}", game.fight.round);
            if game.fight.round.phase == Phase::Fight {
                let foe = game.current.computer.unwrap();
                game.fight.players[1 - foe].health = 1;
                game.fight.players.third.as_mut().unwrap().health = 1;
                (game.fight.round.time, game.fight.round.ticks) = (0, 1);
            }
            game.step(0).unwrap();
            pictures += 1;
        }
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

    #[test]
    #[cfg_attr(
        not(all(has_alpha, has_alpha_key)),
        ignore = "needs the user's ROM set in roms/sfa3.zip"
    )]
    fn in_every_stage_the_wide_view_has_what_the_original_shows() {
        const LEFT: u32 = 2;
        const RIGHT: u32 = 1;
        const WIDE: usize = 512;
        // Between the bars, which are always in the middle.
        const LINES: core::ops::Range<usize> = 48..200;
        let set = game().set;
        for stage in 0..32 {
            let playing = Match { stage, ..Match::default() };
            let mut game = Game::new(set.clone(), playing, stage.into()).unwrap();
            // In the middle once the fight has started, then to one end, and then to the other one.
            for (held, steps) in [(0, 400), (LEFT, 160), (RIGHT, 160), (RIGHT, 160)] {
                for _ in 0..steps {
                    game.step(held | held << 16).unwrap();
                }
                let [wide, original] = [View::Wide, View::Original].map(|view| draw(&game, view));
                let from = usize::try_from(-scene::wide_left(&game.fight)).unwrap();
                let place = game.fight.view.x;
                for line in LINES {
                    let wide = &wide[line * WIDE + from..][..SCREEN.0];
                    let original = &original[line * SCREEN.0..][..SCREEN.0];
                    assert!(wide == original, "stage {stage}, view {place:x}, line {line}");
                }
            }
        }
    }

    #[test]
    #[cfg_attr(
        not(all(has_alpha, has_alpha_key)),
        ignore = "needs the user's ROM set in roms/sfa3.zip"
    )]
    fn what_is_seen_while_nobody_plays_can_be_drawn() {
        // In one of its fights *Rose* takes a projectile in, with an effect whose pictures have more bytes than usual.
        let mut game = Game::new(game().set, Match::arcade(0), 3).unwrap();
        for picture in 0..5300 {
            game.step(0).unwrap();
            if picture % 5 == 0 {
                draw(&game, View::Wide);
            }
        }
    }
}
