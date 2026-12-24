//! The order of the screens of the arcade around the fights: the title, the choice of the characters, the map
//! and who is going to fight. After each one, what the winner says and, for who loses, the seconds to go on.

use super::{CONTINUED, Game, Match, ROUNDS_TO_WIN, SCREEN_PAUSE, next_bonus};
use crate::{
    DataError,
    fight::{BALROG, BISON, Character, Fight, KEN, RYU, input, score},
    hud::Record,
    ladder::Ladder,
    rng::Rng,
    rom::Program,
    screens::{
        Beaten, Canvas, Continue, Decision, Ending, Event, Quote, Select, Shown, Title, Versus,
    },
    sound::orders,
    stage,
};
use alloc::{boxed::Box, vec::Vec};

pub(super) enum Screen {
    Title(Title),
    Select(Select),
    /// The map before a fight.
    Travel(Select),
    Versus(Versus),
    /// With the player that has won.
    Quote(Quote, usize),
    Continue(Continue),
    Ending(Box<Ending>),
}

/// What comes after a screen.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Next {
    Title,
    /// With who each player starts.
    Select([Option<u8>; 2]),
    Travel,
    Versus,
    Fight,
    Continue,
}

/// The game of the arcade.
pub(super) struct Arcade {
    /// Nothing during the fights.
    pub screen: Option<Screen>,
    next: Option<Next>,
    /// Two players fight each other.
    is_duel: bool,
    beaten: Beaten,
    /// Who the player had, and against who, when they lost.
    lost: Option<[Shown; 2]>,
    held: u16,
    /// The computer has won some round of the game.
    pub has_lost: bool,
}

impl Arcade {
    pub fn new(program: &Program, rng: &Rng) -> Result<Self, DataError> {
        Ok(Self {
            screen: Some(Screen::Title(Title::new(program, rng)?)),
            next: None,
            is_duel: false,
            beaten: Beaten::default(),
            lost: None,
            held: !0,
            has_lost: false,
        })
    }

    pub fn waits_for_start(&self) -> bool {
        self.next.is_none()
            && match &self.screen {
                Some(Screen::Title(_)) => true,
                Some(Screen::Continue(screen)) => screen.is_counting(),
                _ => false,
            }
    }

    pub fn canvas(&self, program: &Program) -> Result<Option<Canvas<'_>>, DataError> {
        Ok(match &self.screen {
            None => None,
            Some(Screen::Title(title)) => Some(title.canvas(program)?),
            Some(Screen::Select(screen) | Screen::Travel(screen)) => Some(screen.canvas(program)?),
            Some(Screen::Versus(versus)) => Some(versus.canvas(program)?),
            Some(Screen::Quote(quote, _)) => Some(quote.canvas(program)?.0),
            Some(Screen::Continue(screen)) => Some(screen.canvas(program)?),
            // It draws itself.
            Some(Screen::Ending(_)) => None,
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
            if self.ended >= SCREEN_PAUSE {
                arcade.next = None;
                self.open(next)?;
            }
            return Ok(true);
        }
        self.frames += 1;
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
        sounds.into_iter().for_each(|order| self.orders.push(order));
        Ok(true)
    }

    fn advance_screen(
        &mut self,
        inputs: [u16; 2],
        sounds: &mut Vec<u16>,
    ) -> Result<Option<Next>, DataError> {
        let Self { rom, fight, ladder, bonuses, arcade, palettes, stage, .. } = self;
        let (program, Some(arcade)) = (&rom.program, arcade) else { return Ok(None) };
        Ok(match &mut arcade.screen {
            Some(Screen::Title(title)) => {
                title.step(program)?;
                let starts = inputs.map(|input| input & input::START);
                let pressed = starts[0] | starts[1] << 1;
                let is_new = arcade.held == 0 && pressed != 0;
                arcade.held = pressed;
                is_new.then(|| {
                    let second = (starts[1] != 0).then_some(KEN.index);
                    arcade.is_duel = second.is_some();
                    (arcade.beaten, arcade.lost) = (Beaten::default(), None);
                    arcade.has_lost = false;
                    (*ladder, *bonuses) = (None, 0);
                    Next::Select([Some(RYU.index), second])
                })
            }
            Some(Screen::Select(select)) => match select.step(program, inputs, sounds)? {
                Some(Event::First(first)) => {
                    let list = match *ladder {
                        Some(ladder) => ladder,
                        None => Ladder::new(program, character(first), &mut fight.rng)?,
                    };
                    // Two players only fight in the stage of its first opponent.
                    *ladder = (!arcade.is_duel).then_some(list);
                    let opponent = list.opponent();
                    arcade.beaten.next = opponent;
                    select.set_next(opponent);
                    None
                }
                Some(Event::Done) => {
                    let [one, two] = select.chosen();
                    let colors = [one, two].map(|one| one.map_or(0, |one| one.outfit));
                    let [one, two] = [one, two].map(|one| one.map(|one| one.character));
                    let one = one.unwrap_or(RYU.index);
                    // Before *Champion Edition* nobody fights against themselves: the opponent takes the last character of the
                    // player, or stays as the one that has just won (`0x3DA6`).
                    let next = arcade.beaten.next;
                    let lost = arcade.lost.map(|both| both.map(|one| one.character));
                    let rival = two.unwrap_or(match lost {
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
                    self.current.players = [character(one), character(rival)];
                    self.current.outfits = colors;
                    self.current.stage = stage::from_super(next.into());
                    self.current.computer =
                        if arcade.is_duel { None } else { self.playing.computer };
                    self.fight = self.current.start_after(program, &self.fight, self.rank)?;
                    Some(Next::Versus)
                }
                None => None,
            },
            Some(Screen::Travel(map)) => {
                let is_done = map.step(program, inputs, sounds)? == Some(Event::Done);
                arcade.beaten.is_last_known |= is_done && arcade.beaten.next == BISON.index;
                is_done.then_some(Next::Versus)
            }
            Some(Screen::Versus(versus)) => versus.step(program)?.then_some(Next::Fight),
            Some(Screen::Quote(quote, winner)) => quote.step(program)?.then_some({
                if arcade.is_duel {
                    Next::Select(fight.fighters.each_ref().map(|one| Some(one.character.index)))
                } else if *winner == 0 {
                    // Nobody travels to a bonus stage.
                    if fight.is_bonus() { Next::Fight } else { Next::Travel }
                } else {
                    Next::Continue
                }
            }),
            Some(Screen::Continue(screen)) => match screen.step(program, inputs[0], sounds)? {
                Some(Decision::Continue) => {
                    arcade.lost.map(|[own, _]| Next::Select([Some(own.character), None]))
                }
                Some(Decision::GameOver) => Some(Next::Title),
                None => None,
            },
            Some(Screen::Ending(ending)) => {
                if ending.shows_fight() {
                    ending.step_fight(program, fight, stage, palettes)?;
                }
                ending.step(program, inputs[0], sounds)?.then_some(Next::Title)
            }
            None => None,
        })
    }

    /// The last opponent has been beaten: nobody speaks, and the fight is still seen as the end starts.
    pub(super) fn starts_ending(&self) -> bool {
        self.arcade.as_ref().is_some_and(|arcade| !arcade.is_duel)
            && !self.fight.is_bonus()
            && self.fight.wins[0] == ROUNDS_TO_WIN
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
        let character = self.fight.fighters[0].character.index;
        let ending = Ending::new(
            &self.rom.program,
            character,
            (self.fight.rng, self.fight.clock),
            arcade.has_lost,
        )?;
        self.orders.push(ending.music());
        arcade.screen = Some(Screen::Ending(Box::new(ending)));
        self.ladder = None;
        (self.frames, self.ended) = (0, 0);
        Ok(())
    }

    fn open(&mut self, next: Next) -> Result<(), DataError> {
        (self.frames, self.ended) = (0, 0);
        // What is heard goes on until something else is asked for.
        if matches!(next, Next::Title | Next::Select(_)) {
            orders::SILENCE.into_iter().for_each(|order| self.orders.push(order));
        }
        let Self { rom, fight, arcade, .. } = self;
        let (program, Some(arcade)) = (&rom.program, arcade) else { return Ok(()) };
        let (screen, music) = match next {
            Next::Title => {
                self.hud.set_record(self.hud.record().next_game());
                fight.fighters.iter_mut().for_each(|fighter| fighter.score = 0);
                self.rank = None;
                arcade.held = !0;
                (Some(Screen::Title(Title::new(program, &fight.rng)?)), None)
            }
            Next::Select(players) => {
                let select = Select::new(program, players, arcade.beaten)?;
                let music = select.music();
                (Some(Screen::Select(select)), Some(music))
            }
            Next::Travel => {
                let from = stage::number_in(program, self.last_stage) as u8;
                let ladder = self.ladder.as_ref();
                let map = Select::travel(program, shown(fight)[0], from, arcade.beaten, ladder)?;
                (Some(Screen::Travel(map)), None)
            }
            Next::Versus => {
                let versus = Versus::new(program, shown(fight))?;
                let music = versus.music();
                (Some(Screen::Versus(versus)), Some(music))
            }
            Next::Continue => {
                let own = arcade.lost.map_or(shown(fight)[0], |[own, _]| own);
                let screen = Continue::new(program, own)?;
                let music = screen.music(program);
                (Some(Screen::Continue(screen)), Some(music))
            }
            Next::Fight => (None, None),
        };
        arcade.screen = screen;
        match music {
            Some(music) => self.orders.push(music),
            None if next == Next::Fight => {
                let record = self.hud.record();
                self.enter(record)?;
            }
            None => {}
        }
        Ok(())
    }

    /// The end of a fight: the next one is prepared, and somebody speaks before it.
    pub(super) fn finish_fight(&mut self, record: Record) -> Result<(), DataError> {
        let program = &self.rom.program;
        let was_bonus = self.fight.is_bonus();
        let winner = usize::from(!was_bonus && self.fight.wins[0] != ROUNDS_TO_WIN);
        let Some(arcade) = &mut self.arcade else { return Ok(()) };
        let shown = shown(&self.fight);
        self.rank = self.fight.next_rank(program, Some(winner == 0))?;
        let clock = self.fight.clock;
        self.hud.set_record(record.next_fight());
        arcade.lost = None;
        let is_duel = arcade.is_duel;
        if !was_bonus {
            self.last_stage = self.current.stage;
        }
        let mut bonus = None;
        if winner == 0 && !was_bonus && !arcade.is_duel {
            let last = self.ladder.map_or(0, |ladder| ladder.opponent());
            arcade.beaten.who[usize::from(last)] = true;
            self.ladder = self.ladder.and_then(Ladder::next);
            if let Some(ladder) = self.ladder {
                arcade.beaten.next = ladder.opponent();
                arcade.beaten.bosses |= arcade.beaten.next == BALROG.index;
                bonus = next_bonus(self.bonuses, ladder.beaten());
            }
        } else if winner == 1 {
            arcade.lost = Some(shown);
        }
        let mut rng = self.fight.rng;
        if winner == 0 && !arcade.is_duel {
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
        let is_lost_by_both = self.fight.is_lost_by_both(program);
        let quote = (!was_bonus && !is_lost_by_both)
            .then(|| Quote::new(program, shown, winner, &mut rng, clock))
            .transpose()?;
        self.fight.rng = rng;
        self.fight = self.current.start_after(program, &self.fight, self.rank)?;
        if winner == 1 && !arcade.is_duel {
            score::add(&mut self.fight.fighters[0].score, CONTINUED);
        }
        match quote {
            Some(quote) => {
                let music = quote.music();
                arcade.screen = Some(Screen::Quote(quote, winner));
                (self.frames, self.ended) = (0, 0);
                self.orders.push(music);
                Ok(())
            }
            None if is_lost_by_both && is_duel => {
                self.open(Next::Select(shown.map(|one| Some(one.character))))
            }
            None if is_lost_by_both => self.open(Next::Continue),
            None => self.open(Next::Travel),
        }
    }
}
