//! The game for Linux, macOS and Windows. It uses SDL3 for the window, the sound, the keyboard
//! and the gamepads.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod controls;
mod menu;
mod mods;
mod settings;
mod sound;

use controls::PadButton;
use fightnow_core::{
    DataError,
    any::{AnyGame, AnyMatch, AnySet},
    fight::input,
    game::View,
    mods::Mod,
    rom::{Kind, is_key},
    smooth::{Look, Smoother},
    training::Order,
};
use menu::{Menu, Press, Request, Style};
use sdl3::{
    EventPump,
    dialog::{DialogFileFilter, show_open_file_dialog},
    event::Event,
    filesystem::{get_base_path, get_pref_path},
    gamepad::{Axis, Button, Gamepad},
    joystick::JoystickId,
    keyboard::Scancode,
    messagebox::{MessageBoxFlag, show_simple_message_box},
    pixels::{Color, PixelFormat},
    render::{BlendMode, FRect, ScaleMode, Texture, WindowCanvas},
};
use settings::Settings;
use sound::Speaker;
use std::{
    env, fs,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::mpsc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

type Failure = Box<dyn std::error::Error>;

/// 167,680 cycles of a 10 MHz clock: 59.64 frames per second, whatever the monitor does.
const FRAME: Duration = Duration::from_nanos(16_768_000);
/// After a longer stop the game goes on from where it was.
const LONGEST_DELAY: Duration = FRAME.saturating_mul(4);
/// How far a stick has to go, of 32,767.
const STICK: i16 = 16_384;
const TRIGGER: i16 = 8_192;
/// The arcade monitor shows its pixels as 4:3.
const WINDOW: (u32, u32) = (1152, 864);

const TEXT: Color = Color::RGB(245, 246, 255);
const BRIGHT: Color = Color::RGB(255, 210, 31);
const FAINT: Color = Color::RGB(160, 184, 245);
const BAR: Color = Color::RGB(36, 86, 208);
const SHADE: Color = Color::RGBA(8, 12, 40, 200);

/// What the training is asked with, in the order of [`Order::ALL`].
const ORDER_KEYS: [Scancode; 3] = [Scancode::_1, Scancode::_2, Scancode::_3];

const MODS_OFF: &str = "Some mod is wrong, and they are now off";
/// Behind the menu, the picture has a point for each square of this many, and is darker.
const BLUR: usize = 8;
const DARK: u32 = 3;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let text = error.to_string();
            eprintln!("{text}");
            // Without a window there is nothing else to tell it with. It can fail too.
            let _ = show_simple_message_box(MessageBoxFlag::ERROR, "fightnow", &text, None);
            ExitCode::FAILURE
        }
    }
}

/// `mods` changes the ROM set before the game starts.
fn load_game(
    (path, data): (&Path, &[u8]),
    playing: impl Fn(Kind) -> AnyMatch,
    mods: impl Fn(&mut AnySet) -> Result<(), String>,
) -> Result<AnyGame, String> {
    let context = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
    let mut set = AnySet::from_zip(data, &keys(path)).map_err(|e| context(&e))?;
    mods(&mut set)?;
    // Not the same order of the opponents each time.
    let luck =
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_millis() as u16);
    guarded(|| {
        let playing = playing(set.kind());
        AnyGame::new(set, playing, luck)
    })
    .map_err(|e| context(&e))
}

/// The keys that are next to a ROM set.
fn keys(path: &Path) -> Vec<Vec<u8>> {
    let folder = path.parent().filter(|folder| !folder.as_os_str().is_empty());
    let files = fs::read_dir(folder.unwrap_or(Path::new("."))).into_iter().flatten().flatten();
    let is_named = |path: &PathBuf| path.extension().is_some_and(|one| one == "key");
    let read = |path: PathBuf| fs::read(path).ok().filter(|data| is_key(data));
    files.map(|file| file.path()).filter(is_named).filter_map(read).collect()
}

/// Does something of the game. The data of a mod can break its rules in ways that nobody expects.
fn guarded<T>(what: impl FnOnce() -> Result<T, DataError>) -> Result<T, String> {
    let result = catch_unwind(AssertUnwindSafe(what));
    result.map_err(|_| "there is something wrong in it".to_owned())?.map_err(|e| e.to_string())
}

/// Where the ROM set can be when nobody says it.
fn usual_places(last: Option<PathBuf>) -> Vec<PathBuf> {
    let folders = [get_base_path().ok().map(Path::to_path_buf), Some(PathBuf::new())];
    let names = ["sf2.zip", "sf2ce.zip", "ssf2.zip", "sfa3.zip", "sfa3u.zip"];
    let places = names.into_iter().flat_map(|name| [name.to_owned(), format!("roms/{name}")]);
    let usual =
        folders.iter().flatten().flat_map(|folder| places.clone().map(|name| folder.join(name)));
    last.into_iter().chain(usual).filter(|path| path.is_file()).collect()
}

/// The picture without its details, so that the letters over it can be read.
fn blurred(picture: &[u8], columns: usize) -> Vec<u8> {
    let stride = columns * 4;
    let (width, height) = (columns / BLUR, picture.len() / stride / BLUR);
    let mut small = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let mut sum = [0; 3];
            for (i, sum) in sum.iter_mut().enumerate() {
                for row in 0..BLUR {
                    let start = (y * BLUR + row) * stride + x * BLUR * 4 + i;
                    let points = picture[start..].iter().step_by(4).take(BLUR);
                    *sum += points.map(|point| u32::from(*point)).sum::<u32>();
                }
            }
            let points = (BLUR * BLUR) as u32 * DARK;
            small.extend(sum.map(|sum| (sum / points) as u8));
            small.push(255);
        }
    }
    small
}

/// The fight, whether there are two players, and the mods.
type Choice = (AnyMatch, bool, Vec<String>);

struct App {
    settings: Settings,
    saved: Settings,
    settings_path: Option<PathBuf>,
    /// Where the mods are.
    mods: Option<PathBuf>,
    menu: Menu,
    /// The menu is open, and the game waits.
    paused: bool,
    game: Option<AnyGame>,
    /// What the game was started with.
    started: Choice,
    gamepads: Vec<Gamepad>,
    /// What was held when the menu was closed. It does nothing until it is released.
    stale: u32,
}

impl App {
    fn new() -> Self {
        let folder = get_pref_path("fightnow", "fightnow").ok();
        let settings_path = folder.as_ref().map(|folder| folder.join("settings.txt"));
        let mods = folder.map(|folder| folder.join("mods"));
        let text = settings_path.as_ref().and_then(|path| fs::read_to_string(path).ok());
        let settings = Settings::read(&text.unwrap_or_default());
        let mut app = Self {
            saved: settings.clone(),
            started: (settings.playing(), settings.controls.two, Vec::new()),
            settings,
            settings_path,
            mods,
            menu: Menu::default(),
            paused: true,
            game: None,
            gamepads: Vec::new(),
            stale: 0,
        };
        app.list_mods();
        app
    }

    /// Looks at the folder of the mods. Those that are not there any more, or are broken, are off.
    fn list_mods(&mut self) {
        self.menu.mods = mods::list(self.mods.as_deref());
        let works = |file: &String| self.menu.mods.iter().any(|one| one.works && one.file == *file);
        self.settings.mods.retain(works);
    }

    fn save(&mut self) {
        if self.saved == self.settings {
            return;
        }
        if let Some(path) = &self.settings_path
            && let Err(error) = fs::write(path, self.settings.write())
        {
            self.menu.message = format!("The settings were not saved: {error}");
        }
        self.saved = self.settings.clone();
    }

    /// Opens a ROM set, or adds a mod.
    fn open(&mut self, path: &Path) {
        match fs::read(path) {
            Ok(data) if Mod::is_one(&data) => self.add_mod(path, &data),
            Ok(data) => self.open_rom(path, &data),
            Err(error) => {
                self.menu.message = format!("{}: {error}", path.display());
                self.pause();
            }
        }
    }

    fn add_mod(&mut self, path: &Path, data: &[u8]) {
        let folder = self.mods.as_deref().ok_or_else(|| "There is no folder for it".to_owned());
        match folder.and_then(|folder| mods::install(folder, path, data)) {
            Ok(file) => {
                // The same file can have other changes than before.
                self.started.2.retain(|one| *one != file);
                self.settings.mods.push(file.clone());
                self.settings.mods.sort();
                self.settings.mods.dedup();
                self.list_mods();
                self.save();
                self.pause();
                self.menu.message.clear();
                self.menu.show_mod(&file);
            }
            Err(error) => {
                self.pause();
                self.menu.message = error;
            }
        }
    }

    /// Something went wrong in the game. If it had mods, it is because of them.
    fn stop(&mut self, error: &str) {
        self.game = None;
        self.menu.message = format!("The game stopped: {error}");
        if !self.started.2.is_empty() {
            self.started.2.clear();
            self.settings.mods.clear();
            self.save();
            if let Some(path) = self.settings.rom.clone() {
                self.open(&path);
            }
            self.menu.message = format!("The game stopped: {error}. {MODS_OFF}");
        }
        self.pause();
    }

    fn load(&self, path: &Path, data: &[u8]) -> Result<AnyGame, String> {
        let change = |set: &mut AnySet| mods::apply(self.mods.as_deref(), &self.settings.mods, set);
        let playing = |kind: Kind| {
            let mut settings = self.settings.clone();
            settings.play_kind(kind);
            settings.playing()
        };
        load_game((path, data), playing, change)
    }

    fn open_rom(&mut self, path: &Path, data: &[u8]) {
        let mut game = self.load(path, data);
        let mut message = String::new();
        if let Err(error) = &game
            && !self.settings.mods.is_empty()
        {
            // If it works without the mods, it is because of them.
            let mods = std::mem::take(&mut self.settings.mods);
            let without = self.load(path, data);
            if without.is_ok() {
                message = format!("{error}. {MODS_OFF}");
                game = without;
            } else {
                self.settings.mods = mods;
            }
        }
        match game {
            Ok(game) => {
                self.settings.play_kind(game.kind());
                self.game = Some(game);
                self.started = self.chosen();
                self.paused = false;
                // The working folder can be another one the next time.
                self.settings.rom = fs::canonicalize(path).ok();
                self.save();
                if !message.is_empty() {
                    self.pause();
                }
                self.menu.message = message;
            }
            Err(error) => {
                self.menu.message = error;
                self.pause();
            }
        }
    }

    fn chosen(&self) -> Choice {
        (self.settings.playing(), self.settings.controls.two, self.settings.mods.clone())
    }

    /// Starts the game again, with what was chosen in the menu.
    fn restart(&mut self) {
        if self.game.is_some()
            && self.started.2 != self.settings.mods
            && let Some(path) = self.settings.rom.clone()
        {
            self.open(&path);
            return;
        }
        let Some(game) = &mut self.game else { return };
        if let Err(error) = game.set_match(self.settings.playing()) {
            self.stop(&error.to_string());
            return;
        }
        self.started = self.chosen();
        self.paused = false;
    }

    /// Tells the menu how the game is.
    fn tell_menu(&mut self) {
        self.menu.has_game = self.game.is_some();
        self.menu.changed = self.started != self.chosen();
        self.menu.opponent = self
            .game
            .as_ref()
            .and_then(AnyGame::opponents)
            .map(|(beaten, length)| (beaten + 1, length));
    }

    /// Whether the game waits for the start button of this gamepad.
    fn is_start_for_game(&self, which: JoystickId) -> bool {
        let Some(game) = &self.game else { return false };
        let is_it = |pad: &Gamepad| pad.id().is_ok_and(|id| id == which);
        let pad = self.gamepads.iter().position(is_it).unwrap_or(0);
        let player = self.settings.controls.owner(pad, self.gamepads.len());
        game.waits_for_start() || game.is_invited(player)
    }

    /// Does what a key or a button of the training asks for, if they are not for a blow. Returns whether it was one.
    fn train(&mut self, event: &Event) -> bool {
        const BUTTONS: [Button; 3] = [Button::LeftStick, Button::RightStick, Button::Back];
        if self.paused || !self.settings.is_training() {
            return false;
        }
        let place = match *event {
            Event::KeyDown { scancode: Some(key), repeat: false, .. } => {
                let place = ORDER_KEYS.iter().position(|one| *one == key);
                place.filter(|_| !self.settings.controls.uses_key(key))
            }
            Event::GamepadButtonDown { button, .. } => {
                let place = BUTTONS.iter().position(|one| *one == button);
                place.filter(|_| !self.settings.controls.uses_button(PadButton::Button(button)))
            }
            _ => None,
        };
        let Some(order) = place.map(|place| Order::ALL[place]) else { return false };
        // The computer cannot do what somebody else recorded.
        if let Some(game) = &mut self.game
            && (order == Order::Reset || !self.settings.has_computer())
        {
            game.train(order);
        }
        true
    }

    fn pause(&mut self) {
        self.paused = true;
        self.menu.open();
    }

    fn gamepad_input(gamepad: &Gamepad) -> u16 {
        let (x, y) = (gamepad.axis(Axis::LeftX), gamepad.axis(Axis::LeftY));
        let on = |button| gamepad.button(button);
        let mut held = 0;
        for (is_held, bit) in [
            (x > STICK || on(Button::DPadRight), input::RIGHT),
            (x < -STICK || on(Button::DPadLeft), input::LEFT),
            (y > STICK || on(Button::DPadDown), input::DOWN),
            (y < -STICK || on(Button::DPadUp), input::UP),
        ] {
            held |= if is_held { bit } else { 0 };
        }
        held
    }

    fn inputs(&mut self, events: &EventPump) -> u32 {
        let keyboard = events.keyboard_state();
        let pressed: Vec<_> = self
            .gamepads
            .iter()
            .map(|gamepad| {
                let button = move |button| match button {
                    PadButton::Button(button) => gamepad.button(button),
                    PadButton::LeftTrigger => gamepad.axis(Axis::TriggerLeft) > TRIGGER,
                    PadButton::RightTrigger => gamepad.axis(Axis::TriggerRight) > TRIGGER,
                };
                (Self::gamepad_input(gamepad), button)
            })
            .collect();
        let gamepads: Vec<_> = pressed
            .iter()
            .map(|(directions, button)| (*directions, button as &dyn Fn(PadButton) -> bool))
            .collect();
        // In a training some of the keys to start have another use.
        let controls = &self.settings.controls;
        let is_order = |key: Scancode| {
            self.settings.is_training() && ORDER_KEYS.contains(&key) && !controls.uses_key(key)
        };
        let held =
            controls.inputs(|key| keyboard.is_scancode_pressed(key) && !is_order(key), &gamepads);
        self.stale &= held;
        held & !self.stale
    }

    /// What an event does in the menu.
    fn use_menu(&mut self, event: &Event) -> Option<Request> {
        match event {
            Event::KeyDown { .. } => self.menu.pad = false,
            Event::GamepadButtonDown { .. } => self.menu.pad = true,
            _ => {}
        }
        let press = match *event {
            Event::KeyDown { scancode: Some(key), repeat, .. } => {
                if !repeat && self.menu.key(key, &mut self.settings) {
                    return None;
                }
                match key {
                    Scancode::Up => Press::Up,
                    Scancode::Down => Press::Down,
                    Scancode::Left => Press::Left,
                    Scancode::Right => Press::Right,
                    Scancode::Return | Scancode::KpEnter if !repeat => Press::Accept,
                    Scancode::Escape if !repeat => Press::Back,
                    Scancode::C if !repeat => Press::Picture,
                    _ => return None,
                }
            }
            Event::GamepadButtonDown { button, .. } => {
                if self.menu.button(PadButton::Button(button), &mut self.settings) {
                    return None;
                }
                match button {
                    Button::DPadUp => Press::Up,
                    Button::DPadDown => Press::Down,
                    Button::DPadLeft => Press::Left,
                    Button::DPadRight => Press::Right,
                    Button::South => Press::Accept,
                    Button::East => Press::Back,
                    Button::Start => return Some(Request::Play),
                    Button::West => Press::Picture,
                    _ => return None,
                }
            }
            Event::GamepadAxisMotion { axis, value, .. } if value > STICK => {
                match axis {
                    Axis::TriggerLeft => {
                        self.menu.button(PadButton::LeftTrigger, &mut self.settings);
                    }
                    Axis::TriggerRight => {
                        self.menu.button(PadButton::RightTrigger, &mut self.settings);
                    }
                    _ => {}
                }
                return None;
            }
            _ => return None,
        };
        self.menu.press(press, &mut self.settings, self.gamepads.len())
    }

    fn view(&self) -> (View, Look) {
        let view = if self.settings.wide { View::Wide } else { View::Original };
        let Settings { smoothing, blends, between, .. } = self.settings;
        (view, Look { smoothing, blends, between })
    }

    fn draw(
        &self,
        canvas: &mut WindowCanvas,
        texture: &mut Texture,
        blur: &mut Texture,
        picture: &[u8],
    ) -> Result<(), Failure> {
        canvas.set_draw_color(Color::BLACK);
        canvas.clear();
        let (width, height) = canvas.output_size()?;
        let (width, height) = (width as f32, height as f32);
        if self.game.is_some() {
            let (view, Look { smoothing, .. }) = self.view();
            let columns = view.size().0;
            let points = columns * smoothing.scale();
            texture.update(None, picture, points * 4)?;
            // Both views have pixels of the same shape.
            let ratio = columns as f32 / View::Original.size().0 as f32 * 4.0 / 3.0;
            let h = height.min(width / ratio);
            let w = h * ratio;
            let place = FRect::new((width - w) / 2.0, (height - h) / 2.0, w, h);
            if self.paused && !self.menu.bar {
                blur.update(None, &blurred(picture, points), points / BLUR * 4)?;
                canvas.copy(blur, None, place)?;
            } else {
                canvas.copy(texture, None, place)?;
            }
        }
        if self.paused {
            // The letters of SDL have 8 by 8 pixels.
            let size = (8.0 * menu::SIZE.0 as f32, 8.0 * menu::SIZE.1 as f32);
            let scale = (width / size.0).min(height / size.1);
            let scale = if scale > 1.0 { scale.floor() } else { scale };
            let start =
                [width / scale - size.0, height / scale - size.1].map(|rest| (rest / 2.0).floor());
            canvas.set_scale(scale, scale)?;
            if self.menu.bar {
                canvas.set_blend_mode(BlendMode::Blend);
                canvas.set_draw_color(SHADE);
                let top = start[1] + 8.0 * 21.0;
                canvas.fill_rect(FRect::new(0.0, top, width / scale, height / scale - top))?;
            }
            for text in self.menu.texts(&self.settings, self.gamepads.len()) {
                let x = start[0] + 8.0 * text.at.0 as f32;
                let y = start[1] + 8.0 * text.at.1 as f32;
                if text.style == Style::Chosen {
                    canvas.set_draw_color(BAR);
                    let width = 8.0 * text.text.len() as f32 + 8.0;
                    canvas.fill_rect(FRect::new(x - 4.0, y - 3.0, width, 13.0))?;
                }
                canvas.set_draw_color(match text.style {
                    Style::Title | Style::Normal | Style::Chosen => TEXT,
                    Style::Bright => BRIGHT,
                    Style::Faint => FAINT,
                });
                let size = if text.style == Style::Title { 2.0 } else { 1.0 };
                canvas.set_scale(scale * size, scale * size)?;
                canvas.draw_debug_text(&text.text, (x / size, y / size))?;
                canvas.set_scale(scale, scale)?;
            }
            canvas.set_scale(1.0, 1.0)?;
        }
        canvas.present();
        Ok(())
    }
}

fn run() -> Result<(), Failure> {
    // So that a frame waits for the monitor, instead of using the processor all the time.
    sdl3::hint::set("SDL_RENDER_VSYNC", "1");
    let sdl = sdl3::init()?;
    let video = sdl.video()?;
    let controllers = sdl.gamepad()?;
    let window = video
        .window("fightnow", WINDOW.0, WINDOW.1)
        .position_centered()
        .resizable()
        .high_pixel_density()
        .build()?;
    let mut canvas = window.into_canvas();
    let creator = canvas.texture_creator();
    let screen = |(view, Look { smoothing, .. }): (View, Look)| -> Result<_, Failure> {
        let (width, height) = view.size();
        let [width, height] = [width, height].map(|side| side * smoothing.scale());
        let (columns, rows) = (width as u32, height as u32);
        let mut texture = creator.create_texture_streaming(PixelFormat::RGBA32, columns, rows)?;
        // The smooth ones do not have squares to keep.
        let is_fine = smoothing.scale() > 1;
        texture.set_scale_mode(if is_fine { ScaleMode::Linear } else { ScaleMode::Nearest });
        let small = [columns, rows].map(|size| size / BLUR as u32);
        let mut blur = creator.create_texture_streaming(PixelFormat::RGBA32, small[0], small[1])?;
        blur.set_scale_mode(ScaleMode::Linear);
        Ok((texture, blur, vec![0; width * height * 4]))
    };

    let mut app = App::new();
    // The game can be played without sound.
    let mut audio = sdl.audio().map_err(|error| error.to_string());
    if let Err(error) = &audio {
        app.menu.message = format!("There is no sound: {error}");
    }
    let mut speaker: Option<Speaker> = None;
    if let Some(path) = env::args_os().nth(1) {
        app.open(Path::new(&path));
    }
    // It can be a mod.
    if app.game.is_none() && app.menu.message.is_empty() {
        for path in usual_places(app.settings.rom.clone()) {
            app.open(&path);
            if app.game.is_some() {
                break;
            }
        }
    }

    let mut view = app.view();
    let mut smoother = Smoother::default();
    let (mut texture, mut blur, mut picture) = screen(view)?;
    let mut events = sdl.event_pump()?;
    let (send_path, chosen_path) = mpsc::channel();
    let mut fullscreen = false;
    let (mut before, mut pending) = (Instant::now(), Duration::ZERO);
    loop {
        app.tell_menu();
        while let Some(event) = events.poll_event() {
            let was_paused = app.paused;
            let request = match &event {
                Event::Quit { .. } => Some(Request::Quit),
                Event::DropFile { filename, .. } => {
                    app.open(Path::new(filename));
                    None
                }
                Event::GamepadAdded { which, .. } => {
                    app.gamepads.extend(controllers.open(*which));
                    None
                }
                Event::GamepadRemoved { .. } => {
                    app.gamepads.retain(Gamepad::connected);
                    None
                }
                Event::KeyDown { scancode: Some(Scancode::F11), repeat: false, .. } => {
                    app.settings.fullscreen ^= true;
                    None
                }
                // It is for the game if it waits for that player.
                Event::GamepadButtonDown { button: Button::Start, which, .. }
                    if !app.paused && app.is_start_for_game(*which) =>
                {
                    None
                }
                Event::KeyDown { scancode: Some(Scancode::Escape), repeat: false, .. }
                | Event::GamepadButtonDown { button: Button::Start, .. }
                    if !app.paused =>
                {
                    app.pause();
                    None
                }
                _ if app.paused => app.use_menu(&event),
                _ if app.train(&event) => None,
                _ => None,
            };
            match request {
                Some(Request::Play) if app.game.is_some() => app.paused = false,
                Some(Request::Restart) => app.restart(),
                Some(Request::Play) | None => {}
                Some(request @ (Request::ChooseRom | Request::AddMod)) => {
                    let name = if request == Request::AddMod { "Mod" } else { "ROM set" };
                    let filters = [DialogFileFilter { name, pattern: "zip" }];
                    let sender = send_path.clone();
                    let answer = Box::new(move |paths, _: Option<DialogFileFilter>| {
                        // Nobody listens if the game was closed first.
                        let _ = sender.send(paths);
                    });
                    let folder = app.settings.rom.as_deref().and_then(Path::parent);
                    show_open_file_dialog(&filters, folder, false, canvas.window(), answer)
                        .unwrap_or_else(|error| app.menu.message = format!("{error:?}"));
                }
                Some(Request::Quit) => {
                    app.save();
                    return Ok(());
                }
            }
            if was_paused != app.paused {
                app.save();
                app.stale = 0;
                app.stale = if app.paused { 0 } else { app.inputs(&events) };
            }
        }
        match chosen_path.try_recv() {
            Ok(Ok(paths)) => paths.first().into_iter().for_each(|path| app.open(path)),
            Ok(Err(sdl3::dialog::DialogError::Canceled)) | Err(_) => {}
            Ok(Err(error)) => {
                let help = "Drop the file on the window instead.";
                app.menu.message = format!("There is no window to choose files: {error:?}. {help}");
            }
        }
        if fullscreen != app.settings.fullscreen {
            fullscreen = app.settings.fullscreen;
            canvas.window_mut().set_fullscreen(fullscreen)?;
        }

        let now = Instant::now();
        pending = (pending + (now - before)).min(LONGEST_DELAY);
        before = now;
        if app.paused {
            pending = Duration::ZERO;
        }
        // With the sound, the game goes a bit faster or slower to keep up with it.
        let frame = speaker.as_ref().map_or(FRAME, |speaker| speaker.pace(FRAME));
        let mut changed = view != app.view();
        if changed {
            view = app.view();
            (texture, blur, picture) = screen(view)?;
        }
        if !app.paused && app.started != app.chosen() {
            app.restart();
        }
        // Each game sounds in its way.
        if let (Ok(system), Some(game)) = (&audio, &app.game)
            && speaker.as_ref().map(Speaker::format) != Some(game.sound_format())
        {
            match Speaker::new(system, game.sound_format()) {
                Ok(one) => speaker = Some(one),
                Err(error) => {
                    app.menu.message = format!("There is no sound: {error}");
                    (speaker, audio) = (None, Err(error));
                }
            }
        }
        while pending >= frame {
            pending -= frame;
            let inputs = app.inputs(&events);
            let Some(game) = &mut app.game else { break };
            game.widen_walls(app.settings.wide && app.settings.wide_walls);
            game.set_training(app.settings.options());
            if let Err(error) = guarded(|| game.step(inputs)) {
                app.stop(&error);
                break;
            }
            changed = true;
            let samples = game.take_samples();
            if let Some(speaker) = &mut speaker {
                speaker.play(&samples, app.settings.volume);
            }
        }
        if let Some(game) = app.game.as_ref().filter(|_| changed)
            && let Err(error) =
                guarded(|| game.draw_smooth(view.0, view.1, &mut smoother, &mut picture))
        {
            app.stop(&error);
        }
        app.tell_menu();
        app.draw(&mut canvas, &mut texture, &mut blur, &picture)?;
        // Some systems do not wait for the monitor, for example with the window hidden.
        let spent = before.elapsed();
        if spent < Duration::from_millis(3) {
            std::thread::sleep(Duration::from_millis(4) - spent);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_behind_the_menu_is_small_and_dark() {
        // Half red and half white.
        let row = [[240, 0, 0, 255]; 16].into_iter().chain([[240; 4]; 16]);
        let picture: Vec<u8> = (0..24).flat_map(|_| row.clone().flatten()).collect();
        let small = blurred(&picture, 32);
        assert_eq!(small.len(), 4 * 3 * 4);
        assert_eq!(small[4..12], [80, 0, 0, 255, 80, 80, 80, 255]);
    }
}
