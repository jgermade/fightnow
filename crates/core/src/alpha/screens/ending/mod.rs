//! What happens to each character after the last fight (`0x25DBC`): a script brings pictures, stages, people and texts.

mod actor;
mod colors;
mod people;
mod pictures;
mod scenery;
mod signs;
mod sparks;
mod texts;
pub(super) use texts::Credits;

use crate::{
    DataError,
    alpha::{
        AlphaSet,
        character::{byte, long, part, word},
        fight::{Fight, Player, Random, View},
        picture::{Frame, Picture, Seen},
        scene::stage_list,
        sound::orders,
        stage::{self, Animation, Around, GRAPHICS, Stage, page_tile},
    },
    palette::Rgb,
    rom::Memory,
    smooth::Canvas,
    sound::second::Order,
    video::{Object, SCREEN, SCREEN_ORIGIN, TileLayer},
};
use actor::{Actor, Cast, high, put, wide};
use alloc::vec::Vec;
use colors::{Colors, Lists};
use texts::Texts;

/// *Bison*, who is the last one for almost everybody.
const LAST_ONE: u8 = 10;
/// The ending of *Ryu* when it was somebody else.
const OTHER_RYU: u8 = 32;

/// Where somebody has something, for what *Vega* wears.
#[derive(Debug, Clone, Copy, Default)]
struct Worn {
    pair: u16,
    x: i16,
    y: i16,
    is_turned: bool,
}

/// Where somebody has been in the last steps.
#[derive(Debug, Clone)]
struct Trail {
    steps: [(u32, i16, i16, bool); Trail::LONG],
    at: usize,
}

impl Trail {
    const LONG: usize = 32;

    fn now(actor: &Actor) -> (u32, i16, i16, bool) {
        (actor.animation.frame, high(actor.x), high(actor.y), actor.is_turned)
    }

    fn fill(&mut self, actor: &Actor) {
        *self = Self { steps: [Self::now(actor); Self::LONG], at: 0 };
    }

    fn push(&mut self, actor: &Actor) {
        self.at = (self.at + 1) % Self::LONG;
        self.steps[self.at] = Self::now(actor);
    }

    fn before(&self, steps: u8) -> (u32, i16, i16, bool) {
        self.steps[(self.at + Self::LONG - usize::from(steps) % Self::LONG) % Self::LONG]
    }
}

/// How a layer goes (`$-5149`, `$-5145` and `$-5141`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Stays,
    /// As in the fights.
    Follows,
    /// Only the floor goes on (`0x26670`).
    Floor,
}

/// What everybody in the ending can see or change.
#[derive(Clone)]
struct World {
    /// How far the story is (`$1C8`).
    cue: i16,
    stage: Stage,
    colors: Colors,
    /// Where each layer is seen (`$22`), and where it is for who moves with it (`$210`), with 16 bits of fraction.
    views: [[i16; 2]; 3],
    places: [[i32; 2]; 3],
    ways: [Way; 3],
    /// Where the floor is looked from (`$2A0`).
    floor_view: [i16; 2],
    /// How much the layers move upwards (`$-50CE`).
    drift: i16,
    worn: Worn,
    trails: [Trail; 2],
    /// Who won and who lost the last fight, until somebody of the ending takes their place.
    players: [Option<Actor>; 2],
    beaten: u8,
    /// Pictures since the machine started (`$80`).
    pictures: u16,
}

impl World {
    fn origin(&self, layer: u8) -> [i16; 2] {
        match usize::from(layer / 4) {
            0 => [0; 2],
            layer => self.places[(layer - 1).min(2)].map(high),
        }
    }

    /// Somebody starts where one of the players was (`0xAADAC`).
    fn take_player(&mut self, actor: &mut Actor) {
        const LOSER: u8 = 2;
        let Some(player) = &mut self.players[usize::from(actor.source == LOSER)] else { return };
        put(&mut actor.x, high(player.x));
        put(&mut actor.y, high(player.y));
        actor.is_turned = player.is_turned;
        actor.part = player.part | actor.part & 0xFF;
        actor.palette = player.palette;
        actor.layer = player.layer;
        actor.line = player.line;
        actor.animation = player.animation;
        actor.other = player.is_turned != (actor.source == LOSER);
        player.is_drawn = false;
    }

    /// Everything but some of the objects is darker, or as it was.
    fn dim(&mut self, is_dark: bool) {
        const DARK: u16 = 0x3FFF;
        const OBJECTS: core::ops::Range<usize> = 5 * colors::PALETTE..10 * colors::PALETTE;
        const LAYERS: usize = colors::GROUP * colors::PALETTE;
        let Some(colors) = self.colors.current() else { return };
        for at in OBJECTS.chain(LAYERS..colors.len()) {
            colors[at] = if is_dark { colors[at] & DARK } else { colors[at] | super::BRIGHT };
        }
    }

    /// The color that is behind everything.
    fn light(&mut self, color: u16) {
        const BACKGROUND: usize = 0x7F0;
        if let Some(colors) = self.colors.current() {
            colors[BACKGROUND] = color;
        }
    }
}

/// What the script asks for in a step. If it asks twice for the same, only the last one is done.
#[derive(Clone, Default)]
struct Asked {
    pictures: Option<[u16; 4]>,
    is_over: bool,
    stage: Option<u16>,
    cast: Option<u8>,
    pages: Option<[u16; 3]>,
    clears: Option<u8>,
    places: Option<[u16; 3]>,
    colors: Option<[u16; 4]>,
    fade: Option<u8>,
    is_alone: bool,
}

/// The ending of a character.
#[derive(Clone)]
pub struct Ending {
    /// Whose it is.
    who: u8,
    world: World,
    cast: Cast,
    around: Around,
    /// Steps since it started (`$1CC`).
    count: u16,
    /// Where the script is, and how many steps are left until its next order.
    script: u32,
    wait: Option<u16>,
    is_started: bool,
    /// What is left to do when the tiles of a stage are ready.
    held: Option<Asked>,
    /// The colors that the orders name last, which are shared by some of them.
    lists: Lists,
    fade_lists: Lists,
    is_bright: bool,
    /// The pictures behind, if it is not a stage what is seen.
    pages: [TileLayer; 3],
    has_pages: bool,
    /// It has already been in another stage.
    has_entered: bool,
    order: [u16; 2],
    /// When the names, the music and the silence come (`0x26ED4`).
    timers: [u16; 3],
    done: [bool; 3],
    texts: Texts,
    sounds: Vec<Order>,
    is_over: bool,
}

/// How a fight ended, for who comes in the ending.
pub struct Beaten {
    /// The winner and the loser.
    players: [Actor; 2],
    /// Who the loser was.
    who: u8,
    view: View,
}

impl Beaten {
    /// As they are when somebody has won.
    pub fn new(program: &Memory, fight: &Fight, winner: usize) -> Result<Self, DataError> {
        let body = |player: &Player| body(program, player);
        let loser = &fight.players[1 - winner];
        Ok(Self {
            players: [body(&fight.players[winner])?, body(loser)?],
            who: loser.character.index,
            view: fight.view,
        })
    }
}

/// A player as they are seen.
fn body(program: &Memory, player: &Player) -> Result<Actor, DataError> {
    let mut animation = Animation::at(program, player.animation.frame.address)?;
    animation.left = player.animation.steps;
    animation.mark = [0; 2];
    body_at(program, player.character.index, [player.column(), player.row()], animation).map(
        |body| Actor {
            is_turned: player.looks_right,
            palette: crate::alpha::scene::PALETTES * player.side(),
            is_drawn: !player.is_unseen,
            ..body
        },
    )
}

fn body_at(
    program: &Memory,
    who: u8,
    [x, y]: [i16; 2],
    animation: Animation,
) -> Result<Actor, DataError> {
    /// The players move with the second layer.
    const LAYER: u8 = 8;
    Ok(Actor {
        is_there: true,
        is_drawn: true,
        x: wide(x),
        y: wide(y),
        layer: LAYER,
        priority: crate::alpha::scene::OVER_ALL,
        paint: 0xFF,
        part: part(program, who)?,
        animation,
        ..Actor::default()
    })
}

/// What is known of a player from outside, to start an ending as another machine has done.
pub struct Stand {
    /// Which character it is.
    pub who: u8,
    /// Across and upwards.
    pub place: [i16; 2],
    /// To which side.
    pub looks_right: bool,
    /// The first one of theirs.
    pub palette: u8,
    /// The line of the floor.
    pub line: i16,
    /// What is seen of the animation.
    pub frame: u32,
    /// How much is left of the frame, and its flags and marks.
    pub rest: [u8; 4],
}

impl Beaten {
    /// The winner and the loser, as they were.
    pub fn of(program: &Memory, stands: [Stand; 2], view: View) -> Result<Self, DataError> {
        let who = stands[1].who;
        let body = |stand: &Stand| {
            let mut animation = Animation::at(program, stand.frame)?;
            [animation.left, animation.flags] = [stand.rest[0], stand.rest[1]];
            animation.mark = [stand.rest[2], stand.rest[3]];
            body_at(program, stand.who, stand.place, animation).map(|body| Actor {
                is_turned: stand.looks_right,
                palette: stand.palette,
                line: stand.line,
                ..body
            })
        };
        Ok(Self { players: [body(&stands[0])?, body(&stands[1])?], who, view })
    }
}

impl Ending {
    /// The one of a character, over what was seen of the last fight.
    pub fn new(
        program: &Memory,
        who: u8,
        beaten: Beaten,
        stage: Stage,
        colors: Vec<u16>,
    ) -> Result<Self, DataError> {
        const SCRIPTS: u32 = 0x2_6E50;
        const TIMERS: u32 = 0x2_6ED4;
        let who = if who == 0 && beaten.who != LAST_ONE { OTHER_RYU } else { who };
        let timer = |more: u32| word(program, TIMERS + 6 * u32::from(who) + more);
        let order = stage.order(program)?;
        let trail = Trail { steps: [(0, 0, 0, false); Trail::LONG], at: 0 };
        let view = beaten.view;
        let mut world = World {
            cue: 0,
            colors: Colors::new(program, colors, who)?,
            views: [[0; 2]; 3],
            places: [[0; 2]; 3],
            ways: [Way::Stays; 3],
            floor_view: [view.x, view.y],
            drift: 0,
            worn: Worn::default(),
            trails: [trail.clone(), trail],
            beaten: beaten.who,
            players: beaten.players.map(Some),
            pictures: 0,
            stage,
        };
        for layer in 0..3 {
            let (x, y) = world.stage.layers[layer].place(world.stage.shaken);
            world.views[layer] = [x, y];
            world.places[layer] = [wide(x), wide(y)];
        }
        Ok(Self {
            who,
            world,
            cast: Cast::new(),
            around: Around {
                view,
                players: [0x220, 0x2E0],
                ending: stage::Ending::Over,
                ..Around::default()
            },
            count: 0,
            script: long(program, SCRIPTS + 4 * u32::from(who))?,
            wait: None,
            is_started: false,
            held: None,
            lists: Lists::default(),
            fade_lists: Lists::default(),
            is_bright: false,
            pages: read_pages(program, who, [0; 3])?,
            has_pages: false,
            has_entered: false,
            order,
            timers: [timer(0)?, timer(2)?, timer(4)?],
            done: [false; 3],
            texts: Texts::new(),
            sounds: Vec::new(),
            is_over: false,
        })
    }

    /// It has ended.
    pub fn is_over(&self) -> bool {
        self.is_over
    }

    /// What sounds since the last time.
    pub fn take_sounds(&mut self) -> Vec<Order> {
        core::mem::take(&mut self.sounds)
    }

    /// Goes on for a step. The machine counts the pictures and the steps since it started, one in each byte of `pictures`.
    pub fn step(
        &mut self,
        program: &Memory,
        pictures: u16,
        random: &mut Random,
    ) -> Result<(), DataError> {
        let stops = self.world.colors.stops_all();
        self.world.colors.step();
        if stops || self.is_over {
            return Ok(());
        }
        self.world.pictures = pictures;
        self.count = self.count.wrapping_add(1);
        // Whoever looks at them only sees the lowest bits.
        let steps = pictures as u8;
        self.around.view = View { pictures: steps, all_pictures: steps, steps, ..self.around.view };
        if let Some(asked) = self.held.take() {
            self.move_layers(program, random)?;
            self.world.colors.see_live();
            return self.obey_rest(program, asked);
        }
        let asked = self.read(program)?;
        self.obey(program, asked, random)?;
        self.time();
        self.texts.time(program)?;
        self.cast.step(program, &mut self.world, random)?;
        self.move_things(program, random)?;
        self.texts.step(program)?;
        self.move_layers(program, random)
    }

    /// Reads the script (`0x26F9A`).
    fn read(&mut self, program: &Memory) -> Result<Asked, DataError> {
        let mut asked = Asked::default();
        if !core::mem::replace(&mut self.is_started, true) {
            return Ok(asked);
        }
        loop {
            let order = word(program, self.script + 2)?;
            let wait = match self.wait {
                Some(wait) => wait,
                None => word(program, self.script)?,
            };
            self.wait = Some(wait);
            if self.world.colors.is_changing() {
                return Ok(asked);
            }
            let wait = wait.wrapping_sub(1);
            self.wait = Some(wait);
            if wait as i16 > 0 {
                return Ok(asked);
            }
            let count = usize::from(order & 0xF);
            let mut args = [0; 16];
            for (at, arg) in args.iter_mut().enumerate().take(count) {
                *arg = word(program, self.script + 4 + 2 * at as u32)?;
            }
            self.script += 4 + 2 * count as u32;
            self.wait = None;
            self.take(&mut asked, order, args);
            // The end has nothing after it.
            if asked.is_over {
                return Ok(asked);
            }
        }
    }

    /// Notes down an order (`0x27220`).
    fn take(&mut self, asked: &mut Asked, order: u16, args: [u16; 16]) {
        let [group, number, way] = [order >> 4 & 7, order >> 8 & 0xF, order >> 12];
        let first = |from: usize| core::array::from_fn(|at| args[from + at]);
        let three = |from: usize| core::array::from_fn(|at| args[from + at]);
        let is_bright = way != 0;
        match (group, number) {
            (0, 0) => asked.is_over = true,
            (0, 1) => {
                asked.pictures = Some(first(0));
                self.lists = first(4);
                self.is_bright = is_bright;
            }
            (0, 2) => {
                asked.fade = Some(way as u8);
                if matches!(way, 1 | 3) {
                    self.fade_lists = first(0);
                }
            }
            (0, 3) => self.world.cue = args[0] as i16,
            (0, 4) => {
                asked.stage = Some(args[0]);
                self.is_bright = is_bright;
            }
            (0, 5) => {
                asked.cast = Some(args[0] as u8);
                if way != 0xF {
                    self.is_bright = is_bright;
                    self.lists = first(1);
                }
            }
            (0, 6) => asked.pages = Some(three(0)),
            (0, 7) => asked.clears = Some(way as u8),
            (0, 8) => asked.places = Some(three(0)),
            (0, 9) => {
                asked.colors = Some(first(0));
                self.is_bright = is_bright;
            }
            (0, 0xA) => self.world.drift = args[1] as i16,
            (0, 0xB) => asked.is_alone = true,
            (1, _) => {
                let way = order >> 8 & 0xF;
                let second = if way == 3 { Way::Floor } else { Way::Follows };
                self.world.ways = [Way::Follows, second, Way::Follows];
            }
            (3, _) => self.texts.say(three(0)),
            _ => {}
        }
    }

    /// Does what has been asked for, always in the same order (`0x25FC6`).
    fn obey(
        &mut self,
        program: &Memory,
        asked: Asked,
        random: &mut Random,
    ) -> Result<(), DataError> {
        const ORDERS: [[u16; 2]; 6] = [
            [0x1B0E, 0x2461],
            [0x1E0E, 0x4261],
            [0x270E, 0x2641],
            [0x2D0E, 0x4621],
            [0x360E, 0x6241],
            [0x390E, 0x6421],
        ];
        if let Some([first, second, third, order]) = asked.pictures {
            self.put_layers([first, second, third]);
            self.has_pages = true;
            // The game counts them by words.
            self.order = ORDERS[usize::from(order / 2) % ORDERS.len()];
            self.world.colors.show(program, self.lists, self.is_bright)?;
            self.world.ways = [Way::Stays; 3];
        }
        self.is_over |= asked.is_over;
        if let Some(number) = asked.stage {
            self.enter(program, number, random)?;
            // The rest waits until its tiles are ready.
            self.held = Some(asked);
            return Ok(());
        }
        self.obey_rest(program, asked)
    }

    fn obey_rest(&mut self, program: &Memory, asked: Asked) -> Result<(), DataError> {
        if let Some(list) = asked.cast {
            self.cast.bring(program, self.who, list)?;
        }
        if let Some(pages) = asked.pages {
            self.pages = read_pages(program, self.who, pages)?;
        }
        if let Some(what) = asked.clears {
            self.clear(what);
        }
        if let Some(places) = asked.places {
            self.put_layers(places);
        }
        if let Some(orders) = asked.colors {
            self.world.colors.put(program, orders, self.is_bright)?;
        }
        if let Some(way) = asked.fade {
            self.world.colors.change(program, way, self.fade_lists)?;
        }
        if asked.is_alone {
            self.world.players = [None, None];
        }
        Ok(())
    }

    fn put_layers(&mut self, places: [u16; 3]) {
        for (layer, place) in places.into_iter().enumerate() {
            let x = (place & 0xFF00) as i16 >> 4;
            let y = i16::from(place as u8 as i8) << 4;
            self.world.views[layer] = [x, y];
            self.world.places[layer] = [wide(x), wide(y)];
        }
    }

    /// Another stage comes (`0x2694C`).
    fn enter(
        &mut self,
        program: &Memory,
        number: u16,
        random: &mut Random,
    ) -> Result<(), DataError> {
        const VIEW: [i16; 2] = [0x1C0, 0];
        /// One of them is seen as another one.
        const OTHER: (u16, u16) = (0x30, 0x18);
        let number = if number == OTHER.0 { OTHER.1 } else { number };
        self.around.view = View { x: VIEW[0], y: VIEW[1], ..self.around.view };
        self.world.floor_view = VIEW;
        let number = (number / 2) as u8;
        self.world.stage = self.world.stage.after(program, number, &self.around.view, random)?;
        self.world.ways = [Way::Follows; 3];
        self.place();
        self.world.colors.enter(program, &self.world.stage.colors, self.is_bright)?;
        self.has_pages = false;
        self.has_entered = true;
        self.order = self.world.stage.order(program)?;
        Ok(())
    }

    /// Some of what there is goes away (`0x26AA0`).
    fn clear(&mut self, what: u8) {
        const PEOPLE: u8 = 1;
        const THINGS: u8 = 2;
        if what != THINGS {
            self.cast.clear();
        }
        if what != PEOPLE {
            self.world.stage.clear();
        }
        if !matches!(what, PEOPLE | THINGS) {
            self.world.places = [[0; 2]; 3];
            self.texts.clear();
            self.world.players = [None, None];
        }
    }

    /// The names and the music come when it is their time (`0x26528`).
    fn time(&mut self) {
        const MUSIC: u16 = 0x2D;
        for (at, time) in self.timers.into_iter().enumerate() {
            if self.done[at] || time > self.count {
                continue;
            }
            self.done[at] = true;
            match at {
                0 => self.texts.bring_credits(self.who),
                1 => self.sounds.extend([orders::STOP_MUSIC, orders::track(MUSIC)]),
                _ => self.sounds.push(orders::FADE_MUSIC),
            }
        }
    }

    fn move_things(&mut self, program: &Memory, random: &mut Random) -> Result<(), DataError> {
        let World { stage, colors, .. } = &mut self.world;
        // Its things always change the live colors, even if others are seen.
        core::mem::swap(colors.live(), &mut stage.colors);
        let result = stage.move_things(program, &self.around, random);
        core::mem::swap(colors.live(), &mut stage.colors);
        result
    }

    fn move_layers(&mut self, program: &Memory, random: &mut Random) -> Result<(), DataError> {
        const TILES: [u16; 3] = [0x1FF, 0x3FF, 0x7FF];
        self.follow(program, random)?;
        let world = &mut self.world;
        if world.ways[1] == Way::Follows {
            world.places[1][1] = world.places[1][1].wrapping_add(wide(world.drift));
        }
        for (view, tiles) in world.views.iter_mut().zip(TILES) {
            view[1] = (view[1].wrapping_add(world.drift) as u16 & tiles) as i16;
        }
        // The things of a stage go with them too.
        for (layer, place) in world.stage.layers.iter_mut().zip(world.places) {
            [layer.x, layer.y] = place.map(high);
        }
        Ok(())
    }

    /// The layers go as they do in the fights.
    fn follow(&mut self, program: &Memory, random: &mut Random) -> Result<(), DataError> {
        let world = &mut self.world;
        if world.ways == [Way::Stays; 3] {
            return Ok(());
        }
        let [x, y] = world.floor_view;
        self.around.view = View { x, y, ..self.around.view };
        world.stage.move_layers(program, &self.around, random)?;
        self.place();
        Ok(())
    }

    /// Where the layers are because of the stage.
    fn place(&mut self) {
        let world = &mut self.world;
        for (layer, way) in world.ways.into_iter().enumerate() {
            match way {
                Way::Stays => {}
                Way::Follows => {
                    let own = &world.stage.layers[layer];
                    let (x, y) = own.place(world.stage.shaken);
                    world.views[layer] = [x, y];
                    world.places[layer] = [wide(own.x), wide(own.y)];
                }
                Way::Floor => world.views[layer] = world.places[layer].map(high),
            }
        }
    }

    /// The colors that are seen.
    pub fn colors(&self, program: &Memory) -> Result<Vec<u16>, DataError> {
        self.world.colors.all(program)
    }

    /// Everything that is drawn over the layers or among them, from back to front.
    pub fn list(&self, program: &Memory) -> Result<Vec<Object>, DataError> {
        let world = &self.world;
        let mut objects = stage_list(program, &world.stage, true)?;
        objects.extend(self.cast.list(program, world, 6)?);
        objects.extend(self.cast.list(program, world, 4)?);
        for player in world.players.iter().rev().flatten().filter(|one| one.is_drawn) {
            objects.extend(player.list(program, world)?);
        }
        objects.extend(self.cast.list(program, world, 2)?);
        objects.extend(stage_list(program, &world.stage, false)?);
        objects.extend(self.cast.list(program, world, 0)?);
        objects.extend(self.texts.list(program)?);
        Ok(objects)
    }

    /// How each layer is seen, with the lines of the floor that go farther.
    pub fn seen(&self, program: &Memory) -> Result<[Seen<'_>; 3], DataError> {
        /// How far down the hardware has each layer when it is at the start.
        const HEIGHTS: [i32; 3] = [0x100, 0x300, 0x700];
        const TOP: i32 = 16;
        /// The line of the floor that is at the top then.
        const HIGHEST: i32 = 0x3D8;
        let world = &self.world;
        let mut shifts = Vec::new();
        if !self.has_pages {
            for line in 0..SCREEN.1 as i32 {
                let row = HEIGHTS[1] - i32::from(world.views[1][1]) + TOP + line;
                shifts.push(world.stage.floor.shift(program, HIGHEST - (row & 0x3FF))?);
            }
        }
        Ok(core::array::from_fn(|layer| Seen {
            map: if self.has_pages { &self.pages[layer] } else { world.stage.map(layer) },
            x: world.views[layer][0].into(),
            y: HEIGHTS[layer] - i32::from(world.views[layer][1]) + TOP,
            shifts: if layer == 1 { core::mem::take(&mut shifts) } else { Vec::new() },
            ends: None,
        }))
    }

    /// The picture. The ones that are not of a stage have nothing at the sides, so they are in the middle of a wide view.
    pub(crate) fn paint(
        &self,
        set: &AlphaSet,
        frame: Frame,
        canvas: &mut impl Canvas,
    ) -> Result<(), DataError> {
        let program = &set.program;
        let mut objects = self.list(program)?;
        let is_wide = frame.width > SCREEN.0;
        if is_wide && !self.has_pages {
            widen_panel(&mut objects);
        }
        let picture = Picture {
            layers: self.seen(program)?,
            order: self.order,
            objects: &objects,
            colors: &self.colors(program)?,
            room: None,
            beside: None,
        };
        if !is_wide || !self.has_pages {
            picture.paint(&set.graphics, frame, &[], canvas);
            return Ok(());
        }
        let canvas = &mut Middle::new(canvas, frame.width);
        let frame = Frame { width: SCREEN.0, left: 0, ..frame };
        picture.paint(&set.graphics, frame, &[], canvas);
        Ok(())
    }

    /// Whether the light is changing.
    pub fn is_changing(&self) -> bool {
        self.world.colors.is_changing()
    }

    /// How many steps the machine needs to know that a change of light to or from white is over, if one is going on. Most of
    /// the times it is one.
    pub fn delay(&mut self, steps: u8) -> bool {
        self.world.colors.lag = steps;
        self.world.colors.is_uncertain()
    }

    /// It has left the stage of the last fight, or that one has started again.
    pub fn has_entered(&self) -> bool {
        self.has_entered
    }

    /// What can be compared with the machine: its step, its cue, where the layers are, and their order.
    pub fn state(&self) -> (u16, i16, [[i16; 2]; 3], [u16; 2]) {
        (self.count, self.world.cue, self.world.views, self.order)
    }

    /// Who is there, one for each place of the memory of the machine.
    pub fn people(&self) -> impl Iterator<Item = Option<Person>> {
        self.cast.actors.iter().map(|actor| {
            actor.is_there.then(|| Person {
                kind: [actor.kind, actor.sub],
                state: [2 * actor.state as u8, 2 * actor.phase],
                x: actor.x,
                y: actor.y,
                frame: actor.animation.frame,
                is_seen: actor.is_seen,
            })
        })
    }
}

/// What the words are over goes on until the sides of a wide view.
fn widen_panel(objects: &mut Vec<Object>) {
    const TILES: u16 = 0x9000;
    const WIDE: u16 = 0x40;
    const PLACE: u16 = 0x3FF;
    const FIRST: u16 = SCREEN_ORIGIN.0 as u16;
    const LAST: u16 = FIRST + SCREEN.0 as u16 - WIDE;
    let more = |object: Object| {
        let x = match object.x & PLACE {
            FIRST if object.code == TILES => object.x - WIDE,
            LAST if object.code == TILES => object.x + WIDE,
            _ => return [Some(object), None],
        };
        [Some(object), Some(Object { x, ..object })]
    };
    *objects = objects.drain(..).flat_map(more).flatten().collect();
}

/// The middle of a wider picture.
pub(super) struct Middle<'a, C> {
    canvas: &'a mut C,
    /// Of all the picture.
    width: usize,
    /// The first column of the middle.
    first: usize,
}

impl<'a, C: Canvas> Middle<'a, C> {
    /// The one of a picture so wide, whose sides are black.
    pub(super) fn new(canvas: &'a mut C, width: usize) -> Self {
        const BLACK: Rgb = [0; 3];
        let first = (width - SCREEN.0) / 2;
        for place in 0..width * SCREEN.1 {
            if !(first..first + SCREEN.0).contains(&(place % width)) {
                canvas.put(place, BLACK);
            }
        }
        Self { canvas, width, first }
    }
}

impl<C> Middle<'_, C> {
    fn place(&self, place: usize) -> usize {
        place / SCREEN.0 * self.width + place % SCREEN.0 + self.first
    }
}

impl<C: Canvas> Canvas for Middle<'_, C> {
    fn blends(&self) -> bool {
        self.canvas.blends()
    }

    fn put(&mut self, place: usize, color: Rgb) {
        self.canvas.put(self.place(place), color);
    }

    fn put_layers(
        &mut self,
        place: usize,
        front: impl FnOnce() -> Option<Rgb>,
        sprite: impl FnOnce() -> Option<(Rgb, u8)>,
        back: impl FnOnce() -> Rgb,
    ) {
        self.canvas.put_layers(self.place(place), front, sprite, back);
    }
}

/// Somebody, or something, of an ending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Person {
    /// What it is, and which of its kind.
    pub kind: [u8; 2],
    /// What it is doing.
    pub state: [u8; 2],
    /// The column, with 16 bits of fraction.
    pub x: i32,
    /// The row, in the same way.
    pub y: i32,
    /// The picture that it shows.
    pub frame: u32,
    /// It is seen now, or it was when it could be.
    pub is_seen: bool,
}

/// The pictures of each layer, made of pages (`0x26A22`).
fn read_pages(program: &Memory, who: u8, numbers: [u16; 3]) -> Result<[TileLayer; 3], DataError> {
    const LISTS: u32 = 0x2_6D48;
    const TILES: usize = 64;
    let lists = long(program, LISTS + 4 * u32::from(who))?;
    let read = |layer: usize| {
        let start = lists + u32::from(word(program, lists + 2 * u32::from(numbers[layer]))?);
        let side = 8 << layer;
        let in_page = 256 / side;
        let across = TILES / in_page;
        let tile = |column: usize, row: usize| {
            let page = byte(program, start + (row / in_page * across + column / in_page) as u32)?;
            page_tile(program, layer, page.into(), [column as u32, row as u32])
        };
        let map = TileLayer::new(side, (TILES, TILES), 0, tile)?;
        Ok::<_, DataError>(map.with_graphics(GRAPHICS))
    };
    Ok([read(0)?, read(1)?, read(2)?])
}
