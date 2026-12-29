//! The order of the screens of the arcade around the fights: the title, the choice of the characters, the map
//! and who is going to fight. After each one, what the winner says and, for who loses, the seconds to go on.

use super::{CONTINUED, Game, Match, ROUNDS_TO_WIN, attract::Tour, next_bonus, seats::Seat};
use crate::{
    DataError,
    fight::{BALROG, BISON, Character, Fight, KEN, RYU, Rank, input, score},
    hud::{Board, Record},
    ladder::Ladder,
    rng::Rng,
    rom::Program,
    screens::{
        Beaten, Best, Canvas, Continue, Decision, Ending, Event, Quote, Select, Shown, Story,
        Title, Versus,
    },
    sound::orders,
    stage,
};
use alloc::{boxed::Box, vec::Vec};

pub(super) enum Screen {
    Title(Title),
    /// What there is before the title, which also is at its end.
    Story(Box<Story>),
    /// The best scores.
    Best(Best),
    Select(Select),
    /// The map before a fight.
    Travel(Select),
    Versus(Versus),
    /// With the player that has won.
    Quote(Quote, usize),
    Continue(Continue),
    Ending(Box<Ending>),
    /// Somebody has come to fight against who was playing: over what there was, which is a fight if it is nothing.
    Challenge(Challenge),
}

/// The announcement of another player (`0x8654`).
pub(super) struct Challenge {
    frames: u16,
    over: Option<Quote>,
    /// Who both have at the beginning.
    players: [Option<Shown>; 2],
}

/// Frames that it lasts, and those of each color of its text: in *Super Street Fighter II* they are fewer.
const CHALLENGE: u16 = 120;
const CHALLENGE_COLORS: [u16; 2] = [8, 6];
/// Its two lines, as large texts, with each color.
const CHALLENGE_TEXTS: [[u32; 2]; 2] = [[0x19, 0x1A], [0x1B, 0x1C]];
/// What is heard, where the new versions have a side.
const CHALLENGE_SOUND: u16 = 0x15;
const SUPER_CHALLENGE_SOUND: u16 = orders::OWN | 0x38;

impl Challenge {
    fn write(&self, program: &Program, board: &mut Board) -> Result<(), DataError> {
        let each = CHALLENGE_COLORS[usize::from(program.is_super())];
        let color = usize::from(self.frames / each % 2);
        CHALLENGE_TEXTS[color].into_iter().try_for_each(|text| board.large_text(program, text))
    }
}

/// What comes after a screen.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Next {
    Title,
    Story,
    /// A fight that nobody plays.
    Demo,
    Best,
    /// With who each player starts.
    Select([Option<Shown>; 2]),
    Travel,
    Versus,
    Fight,
    Continue,
}

/// Only the first player is there.
const ALONE: [Seat; 2] = [Seat::Playing, Seat::Free(0)];

/// The game of the arcade.
pub(super) struct Arcade {
    /// Nothing during the fights.
    pub screen: Option<Screen>,
    next: Option<Next>,
    seats: [Seat; 2],
    /// Who has pressed START to play against the other one, until there is a moment for it.
    joining: Option<usize>,
    /// Who the last one that lost against another player had, and their points, which are for who comes back in time.
    left: (Shown, u32),
    beaten: Beaten,
    /// Who chose first, whose list of opponents this is.
    first: Option<u8>,
    /// Who the player had, and against who, when they lost.
    lost: Option<[Shown; 2]>,
    /// The buttons of each player: those of the last frame, and those that have just been pressed.
    held: [u16; 2],
    pub pressed: [u16; 2],
    /// The computer has won some round of the game.
    pub has_lost: bool,
    /// What is seen while nobody plays, if there is more than the title.
    pub tour: Option<Tour>,
}

impl Arcade {
    pub fn new(program: &Program, rng: &Rng) -> Result<Self, DataError> {
        Ok(Self {
            screen: Some(Screen::Title(Title::new(program, rng)?)),
            next: None,
            seats: ALONE,
            joining: None,
            left: (Shown { character: RYU.index, outfit: 0 }, 0),
            beaten: Beaten::default(),
            first: None,
            lost: None,
            held: [!0; 2],
            pressed: [0; 2],
            has_lost: false,
            tour: Tour::new(program)?,
        })
    }

    pub fn waits_for_start(&self) -> bool {
        self.next.is_none()
            && match &self.screen {
                _ if self.is_demo() => true,
                Some(Screen::Title(_) | Screen::Story(_) | Screen::Best(_)) => true,
                Some(Screen::Continue(screen)) => screen.left().is_some(),
                _ => false,
            }
    }

    /// Two players fight each other.
    fn is_duel(&self) -> bool {
        self.seats.iter().all(|seat| seat.is_playing())
    }

    /// There is a place for this player.
    pub fn is_invited(&self, player: usize) -> bool {
        let seat = self.seats[player];
        self.asks_for_players() && !self.is_challenged() && !seat.is_playing() && !seat.is_writing()
    }

    /// There is a game that somebody can come to.
    fn asks_for_players(&self) -> bool {
        !self.is_demo()
            && !matches!(
                self.screen,
                Some(
                    Screen::Title(_)
                        | Screen::Story(_)
                        | Screen::Best(_)
                        | Screen::Ending(_)
                        | Screen::Challenge(_)
                )
            )
    }

    /// Somebody has come, and still has to wait.
    pub fn is_challenged(&self) -> bool {
        self.joining.is_some()
    }

    /// The number of who plays alone.
    fn lone_player(&self) -> usize {
        usize::from(!self.seats[0].is_playing())
    }

    /// What is seen in the place of who does not play.
    pub fn write_seats(&self, program: &Program, board: &mut Board) -> Result<(), DataError> {
        if self.write_tour(program, board)? {
            return Ok(());
        }
        let mut seats = self.seats;
        if let Some(leaver) = self.tour.as_ref().and_then(|tour| tour.leaver) {
            seats[self.lone_player()] = leaver;
        }
        if let Some(Screen::Continue(screen)) = &self.screen
            && let Some((seconds, frames)) = screen.left()
        {
            seats[self.lone_player()] = Seat::Leaving(seconds, frames);
        }
        for (player, seat) in seats.into_iter().enumerate() {
            if self.joining != Some(player) {
                seat.write(program, player, board)?;
            } else {
                Seat::hide(player, board);
            }
        }
        Ok(())
    }

    pub fn canvas(&self, program: &Program) -> Result<Option<Canvas<'_>>, DataError> {
        let mut canvas = self.empty_canvas(program)?;
        if let Some(canvas) = &mut canvas
            && !matches!(self.screen, Some(Screen::Title(_)))
        {
            self.write_seats(program, canvas.board_mut())?;
        }
        Ok(canvas)
    }

    /// Without what is seen in the place of who does not play.
    fn empty_canvas(&self, program: &Program) -> Result<Option<Canvas<'_>>, DataError> {
        Ok(match &self.screen {
            None => None,
            Some(Screen::Title(title)) => Some(title.canvas(program)?),
            Some(Screen::Story(story)) => Some(story.canvas(program)?),
            Some(Screen::Best(best)) => Some(best.canvas(program)?),
            Some(Screen::Select(screen) | Screen::Travel(screen)) => Some(screen.canvas(program)?),
            Some(Screen::Versus(versus)) => Some(versus.canvas(program)?),
            Some(Screen::Quote(quote, _)) => Some(quote.canvas(program)?.0),
            Some(Screen::Continue(screen)) => Some(screen.canvas(program)?),
            // It draws itself.
            Some(Screen::Ending(_)) => None,
            Some(Screen::Challenge(challenge)) => match &challenge.over {
                Some(quote) => {
                    let mut canvas = quote.canvas(program)?.0;
                    challenge.write(program, canvas.board_mut())?;
                    Some(canvas)
                }
                None => None,
            },
        })
    }

    pub fn ending(&self) -> Option<&Ending> {
        match &self.screen {
            Some(Screen::Ending(ending)) => Some(ending),
            _ => None,
        }
    }
}

/// Who is seen of a fight.
fn shown(fight: &Fight) -> [Shown; 2] {
    fight
        .fighters
        .each_ref()
        .map(|one| Shown { character: one.character.index, outfit: one.outfit })
}

/// Who somebody has at the beginning, if the other one has the same (`0xD18A` in *Super Street Fighter II*).
fn beside(program: &Program, Shown { character, outfit }: Shown) -> Shown {
    match program {
        _ if program.is_super() => Shown { character, outfit: (outfit + 1) % 8 },
        _ if program.is_champion() => Shown { character, outfit: 1 - outfit.min(1) },
        _ => Shown { character: (character + 1) % 8, outfit },
    }
}

/// What is heard when somebody comes, at one side.
fn challenge_sound(program: &Program, side: usize) -> u16 {
    match side {
        _ if !program.is_super() => CHALLENGE_SOUND,
        0 => SUPER_CHALLENGE_SOUND,
        _ => SUPER_CHALLENGE_SOUND | orders::AT_RIGHT,
    }
}

fn character(index: u8) -> Character {
    Match::character(index).unwrap_or(RYU)
}

impl Game {
    /// Advances a frame of the screens around the fights. Returns false during a fight.
    pub(super) fn step_screen(&mut self, inputs: [u16; 2]) -> Result<bool, DataError> {
        let Some(arcade) = &mut self.arcade else { return Ok(false) };
        if arcade.screen.is_none() {
            return Ok(false);
        }
        if let Some(next) = arcade.next {
            self.ended += 1;
            if self.ended >= self.screen_pause() {
                let Some(arcade) = &mut self.arcade else { return Ok(true) };
                arcade.next = None;
                if arcade.joining.is_none() || !matches!(next, Next::Travel | Next::Versus) {
                    self.open(next)?;
                } else {
                    self.take_challenge()?;
                }
            }
            return Ok(true);
        }
        self.frames += 1;
        if matches!(arcade.screen, Some(Screen::Travel(_) | Screen::Versus(_)))
            && self.take_challenge()?
        {
            return Ok(true);
        }
        let mut sounds = Vec::new();
        let mut next = self.advance_screen(inputs, &mut sounds)?;
        // As in the fights, a button makes some of the screens go twice as fast.
        let is_pressed = (inputs[0] | inputs[1]) & !(input::DIRECTIONS | input::START) != 0;
        let Some(arcade) = &self.arcade else { return Ok(true) };
        let can_hurry = matches!(
            arcade.screen,
            Some(Screen::Travel(_) | Screen::Versus(_) | Screen::Quote(..))
        );
        if next.is_none() && is_pressed && can_hurry {
            next = self.advance_screen(inputs, &mut sounds)?;
        }
        self.arcade.iter_mut().for_each(|arcade| arcade.next = next);
        sounds.into_iter().for_each(|order| self.sound.ask(order));
        Ok(true)
    }

    /// Looks at the buttons of both players, and at who wants to come.
    pub(super) fn step_seats(&mut self, inputs: [u16; 2]) -> Result<(), DataError> {
        let Some(arcade) = &mut self.arcade else { return Ok(()) };
        for (player, input) in inputs.into_iter().enumerate() {
            arcade.pressed[player] = input & !core::mem::replace(&mut arcade.held[player], input);
        }
        if !arcade.asks_for_players() {
            return Ok(());
        }
        let ranking = arcade.tour.as_mut().map(|tour| &mut tour.ranking);
        let mut ranking = ranking;
        for (player, seat) in arcade.seats.iter_mut().enumerate() {
            if seat.is_playing() || arcade.joining.is_some() {
                continue;
            }
            let pressed = arcade.pressed[player];
            let scores = [arcade.left.1, self.fight.fighters[1 - player].score];
            seat.step([inputs[player], pressed], ranking.as_deref_mut(), scores);
            if pressed & input::START != 0 && !seat.is_writing() {
                arcade.joining = Some(player);
            }
        }
        self.name_best();
        Ok(())
    }

    /// Who has the best score can be somebody else now.
    fn name_best(&mut self) {
        let tour = self.arcade.as_ref().and_then(|arcade| arcade.tour.as_ref());
        if let Some(tour) = tour {
            let [first, ..] = tour.ranking.entries();
            self.hud.set_record(self.hud.record().named(first.name));
        }
    }

    /// Who has just lost for good, or won, writes their name if they can. Returns whether they are at it.
    fn step_leaver(&mut self, input: u16) -> bool {
        let Self { arcade, fight, .. } = self;
        let Some(arcade) = arcade else { return false };
        let player = arcade.lone_player();
        let Some(tour) = &mut arcade.tour else { return false };
        let scores = [fight.fighters[player].score, 0];
        let seat = match &mut tour.leaver {
            None => tour.leaver.insert(Seat::leaving(&tour.ranking, scores)),
            Some(seat) => {
                seat.step([input, arcade.pressed[player]], Some(&mut tour.ranking), scores);
                seat
            }
        };
        // There is no more to say there.
        let is_writing = seat.is_writing();
        if !is_writing {
            *seat = Seat::Playing;
        }
        self.name_best();
        is_writing
    }

    /// During a fight, the machine asks for another player, or counts for who has just lost.
    pub(super) fn write_seats(&mut self) -> Result<(), DataError> {
        let program = &self.rom.program;
        let Some(arcade) = &self.arcade else { return Ok(()) };
        match &arcade.screen {
            None => {
                if arcade.is_demo() {
                    self.hud.name_players(program)?;
                }
                arcade.write_seats(program, self.hud.board_mut())
            }
            Some(Screen::Challenge(challenge)) if challenge.over.is_none() => {
                challenge.write(program, self.hud.board_mut())
            }
            Some(_) => Ok(()),
        }
    }

    /// If somebody has asked for it, they sit to play. Returns who each player has then.
    fn admit(&mut self) -> Option<[Option<Shown>; 2]> {
        let program = &self.rom.program;
        let arcade = self.arcade.as_mut()?;
        let player = arcade.joining.take()?;
        let other = 1 - player;
        let mut players = [None; 2];
        players[other] = arcade.seats[other].is_playing().then(|| shown(&self.fight)[other]);
        let is_back = matches!(arcade.seats[player], Seat::Leaving(..));
        let (own, score) = if is_back {
            arcade.left
        } else {
            let character = [RYU, KEN][player].index;
            (Shown { character, outfit: 0 }, 0)
        };
        players[player] =
            Some(if players[other] == Some(own) { beside(program, own) } else { own });
        arcade.seats[player] = Seat::Playing;
        self.fight.fighters[player].score = score;
        for (fighter, seat) in self.fight.fighters.iter_mut().zip(arcade.seats) {
            if seat.is_playing() {
                score::add(&mut fighter.score, CONTINUED);
            }
        }
        Some(players)
    }

    /// Both choose again if somebody has come. Returns whether they have.
    pub(super) fn take_challenge(&mut self) -> Result<bool, DataError> {
        let Some(player) = self.arcade.as_ref().and_then(|arcade| arcade.joining) else {
            return Ok(false);
        };
        let Some(players) = self.admit() else { return Ok(false) };
        self.rank = self.fight.rank().or(self.rank);
        self.open(Next::Select(players))?;
        // Here it is at the side of the other one (`0xC9BC` in *Super Street Fighter II*).
        self.sound.ask(challenge_sound(&self.rom.program, 1 - player));
        Ok(true)
    }

    /// Stops the fight if somebody has come.
    pub(super) fn start_challenge(&mut self) {
        let is_fighting = self.is_fighting()
            && !self.hud.is_waiting()
            && !self.fight.has_ended()
            && self.fight.outcome().is_none();
        if is_fighting {
            self.announce(None);
        }
    }

    /// Announces who has come. Returns whether there was somebody.
    fn announce(&mut self, over: Option<Quote>) -> bool {
        let Some(player) = self.arcade.as_ref().and_then(|arcade| arcade.joining) else {
            return false;
        };
        self.rank = self.fight.rank().or(self.rank);
        let Some(players) = self.admit() else { return false };
        self.sound.ask(challenge_sound(&self.rom.program, player));
        if let Some(arcade) = &mut self.arcade {
            arcade.screen = Some(Screen::Challenge(Challenge { frames: 0, over, players }));
        }
        true
    }

    fn advance_screen(
        &mut self,
        inputs: [u16; 2],
        sounds: &mut Vec<u16>,
    ) -> Result<Option<Next>, DataError> {
        let is_title_over = self.is_title_over();
        let demo = self.arcade.as_ref().and_then(|arcade| arcade.tour.as_ref()?.demo.as_ref());
        let demo_stage = demo.map(|demo| demo.stage);
        if matches!(
            self.arcade.as_ref().and_then(|arcade| arcade.screen.as_ref()),
            Some(Screen::Title(_) | Screen::Story(_) | Screen::Best(_))
        ) && let Some(arcade) = &self.arcade
            && arcade.pressed.iter().any(|pressed| pressed & input::START != 0)
        {
            return Ok(Some(self.begin(inputs)));
        }
        let is_leaving = match self.arcade.as_ref().and_then(|arcade| arcade.screen.as_ref()) {
            Some(Screen::Continue(screen)) => screen.is_flashing(),
            Some(Screen::Ending(ending)) => ending.is_last(),
            _ => false,
        };
        let is_writing = is_leaving && {
            let player = self.arcade.as_ref().map_or(0, Arcade::lone_player);
            self.step_leaver(inputs[player])
        };
        let Self { rom, fight, ladder, arcade, palettes, stage, .. } = self;
        let (program, Some(arcade)) = (&rom.program, arcade) else { return Ok(None) };
        let (player, is_duel) = (arcade.lone_player(), arcade.is_duel());
        Ok(match &mut arcade.screen {
            Some(Screen::Title(title)) => {
                title.step(program)?;
                is_title_over.then_some(Next::Demo)
            }
            Some(Screen::Story(story)) => story.step(program, sounds)?.then_some(Next::Demo),
            Some(Screen::Best(best)) => best.step().then_some(Next::Story),
            Some(Screen::Select(select)) => {
                if let Some(new) = arcade.joining
                    && select.can_join()
                {
                    let players = self.admit().unwrap_or_default();
                    let arcade = self.arcade.as_mut();
                    if let Some(shown) = players[new]
                        && let Some(Screen::Select(select)) =
                            arcade.and_then(|one| one.screen.as_mut())
                    {
                        select.join(new, shown);
                        sounds.push(challenge_sound(&self.rom.program, new));
                    }
                    return Ok(None);
                }
                match select.step(program, inputs, sounds)? {
                    Some(Event::First(first)) => {
                        let list = match *ladder {
                            Some(ladder) => ladder,
                            None => {
                                arcade.first = Some(first);
                                Ladder::new(program, character(first), &mut fight.rng)?
                            }
                        };
                        // Two players fight in the stage of the opponent that comes later.
                        *ladder = Some(list);
                        let opponent = demo_stage.unwrap_or(list.opponent());
                        arcade.beaten.next = opponent;
                        select.set_next(opponent);
                        None
                    }
                    Some(Event::Done) => {
                        let chosen = select.chosen();
                        let colors = chosen.map(|one| one.map_or(0, |one| one.outfit));
                        let chosen = chosen.map(|one| one.map(|one| one.character));
                        let one = chosen[player].unwrap_or(RYU.index);
                        // Before *Champion Edition* nobody fights against themselves: the opponent takes the last character of the
                        // player, or stays as the one that has just won (`0x3DA6`).
                        let next = arcade.beaten.next;
                        let lost = arcade.lost.map(|both| both.map(|one| one.character));
                        let rival = chosen[1 - player].unwrap_or(match lost {
                            _ if one != next || program.is_champion() => next,
                            Some([own, other]) => {
                                if own == next {
                                    other
                                } else {
                                    own
                                }
                            }
                            None => next,
                        });
                        self.current.players[player] = character(one);
                        self.current.players[1 - player] = character(rival);
                        self.current.at_right = player == 1;
                        self.current.outfits = colors;
                        self.current.stage = stage::from_super(next.into());
                        self.current.computer = if is_duel { None } else { self.playing.computer };
                        self.fight = self.current.start_after(program, &self.fight, self.rank)?;
                        if demo_stage.is_some() {
                            self.give_demo();
                            return Ok(Some(Next::Fight));
                        }
                        Some(Next::Versus)
                    }
                    None => None,
                }
            }
            Some(Screen::Travel(map)) => {
                let is_done = map.step(program, inputs, sounds)? == Some(Event::Done);
                arcade.beaten.is_last_known |= is_done && arcade.beaten.next == BISON.index;
                is_done.then_some(Next::Versus)
            }
            Some(Screen::Versus(versus)) => versus.step(program)?.then_some(Next::Fight),
            Some(Screen::Quote(quote, winner)) => {
                let is_over = quote.step(program)?;
                let has_won = *winner == player;
                if quote.is_complete() && has_won && arcade.joining.is_some() {
                    if let Some(Screen::Quote(mut quote, _)) = arcade.screen.take() {
                        quote.be_silent();
                        self.announce(Some(quote));
                    }
                    return Ok(None);
                }
                is_over.then_some(if !has_won {
                    Next::Continue
                } else if fight.is_bonus() {
                    // Nobody travels to a bonus stage.
                    Next::Fight
                } else {
                    Next::Travel
                })
            }
            Some(Screen::Continue(screen)) => {
                let own = arcade.lost.map(|[own, _]| own);
                if let (Some((seconds, frames)), Some(_), Some(own)) =
                    (screen.left(), arcade.joining, own)
                {
                    // The other one plays, and this one still has the seconds that are left.
                    arcade.left = (own, fight.fighters[player].score);
                    arcade.seats[player] = Seat::Leaving(seconds, frames);
                    sounds.push(challenge_sound(program, player));
                    return Ok(self.admit().map(Next::Select));
                }
                match screen.step(program, inputs[player], is_writing, sounds)? {
                    Some(Decision::Continue) => {
                        score::add(&mut fight.fighters[player].score, CONTINUED);
                        let mut players = [None; 2];
                        players[player] = own;
                        Some(Next::Select(players))
                    }
                    Some(Decision::GameOver) => Some(Next::Title),
                    None => None,
                }
            }
            Some(Screen::Challenge(challenge)) => {
                challenge.frames += 1;
                (challenge.frames >= CHALLENGE).then_some(Next::Select(challenge.players))
            }
            Some(Screen::Ending(ending)) => {
                if ending.shows_fight() {
                    ending.step_fight(program, fight, stage, palettes)?;
                }
                ending.step(program, inputs[player], is_writing, sounds)?.then_some(Next::Title)
            }
            None => None,
        })
    }

    /// The last opponent has been beaten: nobody speaks, and the fight is still seen as the end starts.
    pub(super) fn starts_ending(&self) -> bool {
        self.arcade.as_ref().is_some_and(|arcade| {
            !arcade.is_duel() && self.fight.wins[arcade.lone_player()] == ROUNDS_TO_WIN
        }) && !self.fight.is_bonus()
            && self.ladder.is_some_and(|ladder| ladder.next().is_none())
    }

    /// Goes straight to the end of the game of a character, to look at it. The names of the makers can depend on having
    /// lost a round.
    #[doc(hidden)]
    pub fn see_ending(&mut self, index: u8, has_lost: bool) -> Result<(), DataError> {
        self.current.players = [character(index), BISON];
        self.current.stage = BISON.index.into();
        self.fight = self.current.start_after(&self.rom.program, &self.fight, self.rank)?;
        if let Some(arcade) = &mut self.arcade {
            arcade.has_lost = has_lost;
        }
        self.enter(self.hud.record())?;
        self.start_ending()
    }

    pub(super) fn start_ending(&mut self) -> Result<(), DataError> {
        let Some(arcade) = &mut self.arcade else { return Ok(()) };
        let character = self.fight.fighters[arcade.lone_player()].character.index;
        let ending = Ending::new(
            &self.rom.program,
            character,
            (self.fight.rng, self.fight.clock),
            arcade.has_lost,
        )?;
        self.sound.ask(ending.music());
        arcade.screen = Some(Screen::Ending(Box::new(ending)));
        self.ladder = None;
        (self.frames, self.ended) = (0, 0);
        Ok(())
    }

    /// Somebody starts to play.
    pub(super) fn begin(&mut self, inputs: [u16; 2]) -> Next {
        let Some(arcade) = &mut self.arcade else { return Next::Title };
        let starts = inputs.map(|input| input & input::START != 0);
        arcade.seats = [Seat::Playing, if starts[1] { Seat::Playing } else { Seat::Free(0) }];
        (arcade.beaten, arcade.lost) = (Beaten::default(), None);
        (arcade.first, arcade.joining) = (None, None);
        arcade.has_lost = false;
        if let Some(tour) = &mut arcade.tour {
            (tour.demo, tour.leaver) = (None, None);
        }
        (self.ladder, self.bonuses) = (None, 0);
        for fighter in &mut self.fight.fighters {
            fighter.score = 0;
            if starts[1] {
                score::add(&mut fighter.score, CONTINUED);
            }
        }
        let [one, two] = [RYU, KEN].map(|one| Shown { character: one.index, outfit: 0 });
        Next::Select([Some(one), starts[1].then_some(two)])
    }

    pub(super) fn open(&mut self, next: Next) -> Result<(), DataError> {
        (self.frames, self.ended) = (0, 0);
        let has_tour = self.arcade.as_ref().is_some_and(|arcade| arcade.tour.is_some());
        let next = if next == Next::Title && has_tour { Next::Story } else { next };
        // What is heard goes on until something else is asked for.
        if matches!(next, Next::Title | Next::Select(_) | Next::Story | Next::Demo | Next::Best) {
            orders::SILENCE.into_iter().for_each(|order| self.sound.ask(order));
        }
        let demo = (next == Next::Demo).then(|| self.start_demo()).transpose()?;
        let Self { rom, fight, arcade, .. } = self;
        let (program, Some(arcade)) = (&rom.program, arcade) else { return Ok(()) };
        if !matches!(next, Next::Demo | Next::Fight)
            && let Some(tour) = &mut arcade.tour
        {
            (tour.demo, tour.leaver) = (None, None);
        }
        if matches!(next, Next::Title | Next::Story) {
            self.hud.set_record(self.hud.record().next_game());
            fight.fighters.iter_mut().for_each(|fighter| fighter.score = 0);
            self.rank = None;
            arcade.held = [!0; 2];
            (arcade.seats, arcade.joining) = (ALONE, None);
        }
        let (screen, music) = match next {
            Next::Story => {
                let story = Story::new(program, &mut fight.rng)?;
                (Some(Screen::Story(Box::new(story))), Some(Story::MUSIC))
            }
            Next::Best => {
                arcade.seats = ALONE;
                let ranking = arcade.tour.as_ref().map(|tour| tour.ranking);
                let best = ranking.map(|ranking| Best::new(program, ranking)).transpose()?;
                (best.map(Screen::Best), Some(Best::MUSIC))
            }
            Next::Demo => {
                arcade.seats = [Seat::Playing; 2];
                (arcade.beaten, arcade.lost) = (Beaten::default(), None);
                (arcade.first, arcade.joining) = (None, None);
                fight.fighters.iter_mut().for_each(|fighter| fighter.score = 0);
                self.hud.set_record(self.hud.record().next_game());
                let select = Select::new(program, demo.unwrap_or_default(), arcade.beaten)?;
                let music = select.music();
                (Some(Screen::Select(select)), Some(music))
            }
            Next::Title => (Some(Screen::Title(Title::new(program, &fight.rng)?)), None),
            Next::Select(players) => {
                // The round that was going on is not finished.
                self.hud.set_record(self.hud.record().again());
                let select = Select::new(program, players, arcade.beaten)?;
                let music = select.music();
                (Some(Screen::Select(select)), Some(music))
            }
            Next::Travel => {
                let from = stage::number_in(program, self.last_stage) as u8;
                let ladder = self.ladder.as_ref();
                let player = arcade.lone_player();
                let mut players = [None; 2];
                players[player] = Some(shown(fight)[player]);
                let map = Select::travel(program, players, from, arcade.beaten, ladder)?;
                (Some(Screen::Travel(map)), None)
            }
            Next::Versus => {
                let versus = Versus::new(program, shown(fight))?;
                let music = versus.music();
                (Some(Screen::Versus(versus)), Some(music))
            }
            Next::Continue => {
                let own = shown(fight)[arcade.lone_player()];
                let own = arcade.lost.map_or(own, |[own, _]| own);
                let screen = Continue::new(program, own)?;
                let music = screen.music(program);
                (Some(Screen::Continue(screen)), Some(music))
            }
            Next::Fight => (None, None),
        };
        arcade.screen = screen;
        match music {
            Some(music) => self.sound.ask(music),
            None if next == Next::Fight => {
                let record = self.hud.record();
                self.enter(record)?;
            }
            None => {}
        }
        Ok(())
    }

    /// Counts who has lost a fight of two players: they are not an opponent any more (`0x8E18`).
    fn count_duel(&mut self, winner: u8, loser: u8) -> Result<(), DataError> {
        let program = &self.rom.program;
        let (Some(arcade), Some(ladder)) = (&mut self.arcade, &mut self.ladder) else {
            return Ok(());
        };
        let who = &mut arcade.beaten.who;
        let is_known = who[usize::from(loser)];
        let counts = if program.is_champion() {
            !is_known
        } else {
            ladder.remove(winner);
            who[usize::from(winner)] = false;
            !is_known && arcade.first != Some(loser)
        };
        if counts {
            ladder.count_win();
            let level = self.playing.computer.unwrap_or(Rank::USUAL);
            let mut rank = self.rank.map_or_else(|| Rank::new(program, level), Ok)?;
            rank.count_win();
            self.rank = Some(rank);
        }
        // M. Bison is always the last opponent.
        if !program.is_champion() || loser != BISON.index {
            ladder.remove(loser);
            who[usize::from(loser)] = true;
        }
        Ok(())
    }

    /// The end of a fight: the next one is prepared, and somebody speaks before it.
    pub(super) fn finish_fight(&mut self, record: Record) -> Result<(), DataError> {
        let was_bonus = self.fight.is_bonus();
        let is_lost_by_both = self.fight.is_lost_by_both(&self.rom.program);
        let Some(arcade) = &mut self.arcade else { return Ok(()) };
        let shown = shown(&self.fight);
        let was_duel = arcade.is_duel();
        if was_duel && is_lost_by_both {
            self.hud.set_record(record.next_fight());
            return self.open(Next::Select(shown.map(Some)));
        }
        let mut player = arcade.lone_player();
        let winner = match self.fight.wins.iter().position(|wins| *wins == ROUNDS_TO_WIN) {
            _ if was_bonus => player,
            Some(winner) => winner,
            None => 1 - player,
        };
        let has_won = was_duel || winner == player;
        arcade.lost = (!has_won).then(|| [shown[player], shown[winner]]);
        if was_duel {
            player = winner;
            let loser = 1 - winner;
            arcade.seats[loser] = Seat::LOSER;
            arcade.left = (shown[loser], self.fight.fighters[loser].score);
            self.current.at_right = player == 1;
            self.current.computer = self.playing.computer;
            self.count_duel(shown[winner].character, shown[loser].character)?;
        } else {
            self.rank = self.fight.next_rank(&self.rom.program, Some(has_won))?;
        }
        let program = &self.rom.program;
        let Some(arcade) = &mut self.arcade else { return Ok(()) };
        let clock = self.fight.clock;
        self.hud.set_record(record.next_fight());
        if !was_bonus {
            self.last_stage = self.current.stage;
        }
        let own = shown[player].character;
        if has_won && !was_bonus {
            if !was_duel {
                let last = self.ladder.map_or(0, |ladder| ladder.opponent());
                arcade.beaten.who[usize::from(last)] = true;
                self.ladder = self.ladder.and_then(Ladder::next);
                // In *The World Warrior* nobody fights against themselves.
                if !program.is_champion()
                    && let Some(ladder) = &mut self.ladder
                {
                    ladder.remove(own);
                    arcade.beaten.who[usize::from(own)] = false;
                }
            }
        } else if !has_won && !is_lost_by_both && !program.is_champion() {
            let is_left = self.ladder.is_some_and(|ladder| ladder.is_left(own));
            arcade.beaten.who[usize::from(own)] |= arcade.first == Some(own) || !is_left;
        }
        let mut bonus = None;
        if has_won
            && !was_bonus
            && let Some(ladder) = self.ladder
        {
            arcade.beaten.next = ladder.opponent();
            arcade.beaten.bosses |= arcade.beaten.next == BALROG.index;
            bonus = next_bonus(self.bonuses, ladder.wins());
        }
        let mut rng = self.fight.rng;
        if has_won {
            self.current = self.current.against(self.ladder);
        }
        if let Some(stage) = bonus {
            self.bonuses += 1;
            self.current.stage = stage;
            // It does not count as another fight.
            let mut next = self.hud.record();
            next.battle -= 1;
            self.hud.set_record(next);
        }
        // If both have lost nobody speaks.
        let quote = (!was_bonus && !is_lost_by_both)
            .then(|| Quote::new(program, shown, winner, &mut rng, clock))
            .transpose()?;
        self.fight.rng = rng;
        self.fight = self.current.start_after(program, &self.fight, self.rank)?;
        match quote {
            Some(quote) => {
                let music = quote.music();
                arcade.screen = Some(Screen::Quote(quote, winner));
                (self.frames, self.ended) = (0, 0);
                self.sound.ask(music);
                Ok(())
            }
            None if is_lost_by_both => self.open(Next::Continue),
            None => self.open(Next::Travel),
        }
    }
}
