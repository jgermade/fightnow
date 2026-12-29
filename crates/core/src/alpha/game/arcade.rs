//! The game of the arcade: the screens around the fights of *Street Fighter Alpha 3*, and who plays.

use super::{Bout, Game, chat::Chat};
use crate::{
    DataError,
    alpha::{
        AlphaSet,
        character::{Character, Style},
        fight::Winner,
        ladder::Ladder,
        picture::{Frame, Picture, Seen},
        scene,
        screens::{
            Backdrop, Beaten, Choose, Contender, Ending, Enters, GoingOn, Map, Moment, Over,
            Prologue, Quote, Route, Tint, Title, Versus, Wipe, Won, ask, put_plain_colors, tiles,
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
            asked: None,
            champion: 0,
            look: 0,
            remark: 0xFF,
            last_stage: 0,
            speed: 1,
            clock: 0,
            held: [!0; 2],
        })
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
            _ => false,
        }
    }

    pub(super) fn is_invited(&self, player: usize) -> bool {
        let is_open = match &self.screen {
            Some(Screen::Title(_) | Screen::GoingOn(_) | Screen::Over(_) | Screen::Ending(_)) => {
                false
            }
            Some(Screen::Quote(_)) => self.asked.is_none(),
            _ => true,
        };
        is_open && self.wipe.is_none() && !self.seats[player].is_playing
    }

    /// The words at the side of who can come.
    fn asks(&self, program: &Memory) -> Result<Vec<Object>, DataError> {
        let mut objects = Vec::new();
        for side in (0..2).filter(|side| self.is_invited(*side)) {
            objects.extend(ask(program, side)?);
        }
        Ok(objects)
    }

    /// Whoever comes starts from nothing, but for who has just lost.
    fn sit(&mut self, player: usize) {
        let secret = Secret::of(self.held[player]);
        if self.asked.take() != Some(player) {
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
enum Next {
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
    Title,
}

impl Game {
    /// Goes on for a picture of the screens around the fights. Returns false during a fight.
    pub(super) fn step_screen(&mut self, inputs: [u16; 2]) -> Result<bool, DataError> {
        let program = &self.set.program;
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
                let is_over = screen.is_over();
                for player in (0..2).filter(|side| starts[*side]) {
                    arcade.sit(player);
                }
                next = is_over.then_some(Next::Choose);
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
                        Next::Title
                    });
                }
            }
            Some(Screen::GoingOn(screen)) => {
                screen.step(program, arcade.asked.is_some_and(|side| are_pressed[side]))?;
                says.extend(screen.take_orders());
                next = screen.is_over().then_some(Next::Over);
            }
            Some(Screen::Over(screen)) => {
                screen.step(are_pressed != [false; 2]);
                says.extend(screen.take_orders());
                next = screen.is_over().then_some(Next::Title);
            }
            Some(Screen::Ending(ending)) => {
                ending.step(program, u16::from_be_bytes([arcade.clock; 2]), random)?;
                says.extend(ending.take_sounds());
                let is_skipped = starts[arcade.champion];
                next = (ending.is_over() || is_skipped).then_some(Next::Title);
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
            Some(Screen::Title(_) | Screen::Choose(_) | Screen::Ending(_))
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
    fn open(&mut self, next: Next) -> Result<(), DataError> {
        let program = &self.set.program;
        let Some(arcade) = &mut self.arcade else { return Ok(()) };
        let random = &mut self.fight.random;
        match next {
            Next::Title => {
                let colors = core::mem::take(&mut arcade.colors);
                **arcade =
                    Arcade { clock: arcade.clock, colors, wipe: None, ..Arcade::new(program)? };
                arcade.held = [!0; 2];
                self.rank = self.playing.rank(program)?;
                self.fight.round = Default::default();
                self.sound.send(orders::STOP_MUSIC);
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
                    };
                    return self.open(Next::Versus);
                };
                arcade.champion = side;
                let seat = &mut arcade.seats[side];
                let own = seat.contender;
                let index = own.character.index;
                let ladder = match seat.ladder {
                    Some(ladder) => ladder.with(program, index)?,
                    None => Ladder::new(program, index, random)?,
                };
                seat.ladder = Some(ladder);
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
                };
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
                if let Some(Screen::GoingOn(screen)) = &arcade.screen {
                    screen.paint(program, &mut arcade.colors)?;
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
            seat.ladder = next;
            if next.is_none() {
                arcade.champion = winner;
                return self.show_ending(who, winner);
            }
        }
        arcade.seats[loser].is_playing = false;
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
        let is_stage = matches!(
            &arcade.screen,
            None | Some(Screen::Quote(_) | Screen::GoingOn(_) | Screen::Over(_))
        );
        if !is_stage {
            frame.left = -((frame.width - SCREEN.0) as i32 / 2);
        }
        frame.is_only = matches!(&arcade.screen, Some(Screen::Title(_)));
        if let Some(Screen::Ending(ending)) = &arcade.screen {
            ending.paint(&self.set, frame, canvas)?;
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
        let (mut objects, behind) = match &arcade.screen {
            None | Some(Screen::Ending(_)) => {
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
            Some(Screen::Over(screen)) => {
                screen.paint(program, &mut colors)?;
                (over_stage([Vec::new(), screen.list(program)?])?, None)
            }
            Some(Screen::Title(screen)) => {
                screen.paint(program, &mut colors)?;
                (screen.list(program)?, Some((screen.backdrop(), (0x100, false))))
            }
            Some(Screen::Choose(screen)) => {
                screen.paint(program, &mut colors)?;
                (screen.sides(program, apart)?, Some((&arcade.backdrop, (0x100, false))))
            }
            Some(Screen::Prologue(screen)) => {
                screen.paint(program, &mut colors)?;
                (fixed(screen.sides(program, apart)?), Some((&arcade.backdrop, (0x100, false))))
            }
            Some(Screen::Map(screen)) => {
                screen.paint(program, &mut colors)?;
                (fixed(screen.list(program)?), Some((&arcade.map_backdrop, arcade.map_before[0])))
            }
            Some(Screen::Versus(screen)) => {
                screen.paint(program, &mut colors)?;
                own_wipe = screen.wipe().filter(|_| is_wide);
                let list =
                    if is_wide { screen.sides(program, apart) } else { screen.list(program) };
                (fixed(list?), Some((&arcade.backdrop, (0x100, false))))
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
            Some((backdrop, (height, is_other))) => {
                let layers: [Seen; 3] = backdrop.seen(height, is_other);
                let order = backdrop.order;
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
        assert_eq!(go_on(&mut game, 0), "title");
        assert_eq!(plays(&game), [false; 2]);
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
        assert_eq!(go_on(&mut game, 0), "title");
        assert_eq!((plays(&game), game.waits_for_start()), ([false; 2], true));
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
