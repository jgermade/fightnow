//! The game for Linux, macOS and Windows. It uses SDL3 for the window, the sound, the keyboard
//! and the gamepads.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod controls;
mod menu;
mod settings;
mod sound;

use controls::PadButton;
use fightnow_core::{
    fight::input,
    game::{Game, Match, View},
    rom::RomSet,
};
use menu::{Menu, Press, Request};
use sdl3::{
    EventPump,
    dialog::{DialogFileFilter, show_open_file_dialog},
    event::Event,
    filesystem::{get_base_path, get_pref_path},
    gamepad::{Axis, Button, Gamepad},
    keyboard::Scancode,
    messagebox::{MessageBoxFlag, show_simple_message_box},
    pixels::{Color, PixelFormat},
    render::{BlendMode, FRect, ScaleMode, Texture, WindowCanvas},
};
use settings::Settings;
use sound::Speaker;
use std::{
    env, fs,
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

const TEXT: Color = Color::RGB(200, 204, 214);
const CHOSEN: Color = Color::RGB(255, 214, 80);
const SHADE: Color = Color::RGBA(8, 9, 14, 215);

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

fn load_game(path: &Path, playing: Match) -> Result<Game, String> {
    let context = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
    let data = fs::read(path).map_err(|e| context(&e))?;
    let rom = RomSet::from_zip(&data).map_err(|e| context(&e))?;
    // Not the same order of the opponents each time.
    let luck =
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_millis() as u16);
    Game::with_luck(rom, playing, luck).map_err(|e| context(&e))
}

/// Where the ROM set can be when nobody says it.
fn usual_places(last: Option<PathBuf>) -> Vec<PathBuf> {
    let folders = [get_base_path().ok().map(Path::to_path_buf), Some(PathBuf::new())];
    let names = ["sf2.zip", "roms/sf2.zip"];
    let usual = folders.iter().flatten().flat_map(|folder| names.map(|name| folder.join(name)));
    last.into_iter().chain(usual).filter(|path| path.is_file()).collect()
}

struct App {
    settings: Settings,
    saved: Settings,
    settings_path: Option<PathBuf>,
    menu: Menu,
    /// The menu is open, and the game waits.
    paused: bool,
    game: Option<Game>,
    gamepads: Vec<Gamepad>,
    /// What was held when the menu was closed. It does nothing until it is released.
    stale: u32,
}

impl App {
    fn new() -> Self {
        let settings_path =
            get_pref_path("fightnow", "fightnow").ok().map(|folder| folder.join("settings.txt"));
        let text = settings_path.as_ref().and_then(|path| fs::read_to_string(path).ok());
        let settings = Settings::read(&text.unwrap_or_default());
        Self {
            saved: settings.clone(),
            settings,
            settings_path,
            menu: Menu::default(),
            paused: true,
            game: None,
            gamepads: Vec::new(),
            stale: 0,
        }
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

    fn open_rom(&mut self, path: &Path) {
        match load_game(path, self.settings.playing()) {
            Ok(game) => {
                self.game = Some(game);
                self.menu.message.clear();
                self.paused = false;
                // The working folder can be another one the next time.
                self.settings.rom = fs::canonicalize(path).ok();
                self.save();
            }
            Err(error) => {
                self.menu.message = error;
                self.pause();
            }
        }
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
        let held =
            self.settings.controls.inputs(|key| keyboard.is_scancode_pressed(key), &gamepads);
        self.stale &= held;
        held & !self.stale
    }

    /// What an event does in the menu.
    fn use_menu(&mut self, event: &Event) -> Option<Request> {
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
                    Button::East | Button::Start => Press::Back,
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

    fn view(&self) -> View {
        if self.settings.wide { View::Wide } else { View::Original }
    }

    fn draw(
        &self,
        canvas: &mut WindowCanvas,
        texture: &mut Texture,
        picture: &[u8],
    ) -> Result<(), Failure> {
        canvas.set_draw_color(Color::BLACK);
        canvas.clear();
        let (width, height) = canvas.output_size()?;
        let (width, height) = (width as f32, height as f32);
        if self.game.is_some() {
            let columns = self.view().size().0;
            texture.update(None, picture, columns * 4)?;
            // Both views have pixels of the same shape.
            let ratio = columns as f32 / View::Original.size().0 as f32 * 4.0 / 3.0;
            let h = height.min(width / ratio);
            let w = h * ratio;
            let place = FRect::new((width - w) / 2.0, (height - h) / 2.0, w, h);
            canvas.copy(texture, None, place)?;
        }
        if self.paused {
            canvas.set_blend_mode(BlendMode::Blend);
            canvas.set_draw_color(SHADE);
            canvas.fill_rect(None)?;
            // The letters of SDL have 8 by 8 pixels.
            let size = (8.0 * menu::SIZE.0 as f32, 8.0 * menu::SIZE.1 as f32);
            let scale = (width / size.0).min(height / size.1);
            let scale = if scale > 1.0 { scale.floor() } else { scale };
            let start = (width / scale - size.0, height / scale - size.1);
            canvas.set_scale(scale, scale)?;
            let has_rom = self.game.is_some();
            for text in self.menu.texts(&self.settings, self.gamepads.len(), has_rom) {
                canvas.set_draw_color(if text.chosen { CHOSEN } else { TEXT });
                let x = (start.0 / 2.0).floor() + 8.0 * text.at.0 as f32;
                let y = (start.1 / 2.0).floor() + 8.0 * text.at.1 as f32;
                canvas.draw_debug_text(&text.text, (x, y))?;
                if text.chosen {
                    canvas.draw_debug_text(">", (x - 12.0, y))?;
                }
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
    let screen = |view: View| -> Result<_, Failure> {
        let (width, height) = view.size();
        let (columns, rows) = (width as u32, height as u32);
        let mut texture = creator.create_texture_streaming(PixelFormat::RGBA32, columns, rows)?;
        texture.set_scale_mode(ScaleMode::Nearest);
        Ok((texture, vec![0; width * height * 4]))
    };

    let mut app = App::new();
    // The game can be played without sound.
    let speaker = sdl.audio().map_err(|e| e.to_string()).and_then(|audio| Speaker::new(&audio));
    if let Err(error) = &speaker {
        app.menu.message = format!("There is no sound: {error}");
    }
    let mut speaker = speaker.ok();
    if let Some(path) = env::args_os().nth(1) {
        app.open_rom(Path::new(&path));
    } else {
        for path in usual_places(app.settings.rom.clone()) {
            app.open_rom(&path);
            if app.game.is_some() {
                break;
            }
        }
    }

    let mut view = app.view();
    let (mut texture, mut picture) = screen(view)?;
    let mut events = sdl.event_pump()?;
    let (send_path, chosen_path) = mpsc::channel();
    let mut fullscreen = false;
    let (mut before, mut pending) = (Instant::now(), Duration::ZERO);
    loop {
        while let Some(event) = events.poll_event() {
            let was_paused = app.paused;
            let request = match &event {
                Event::Quit { .. } => Some(Request::Quit),
                Event::DropFile { filename, .. } => {
                    app.open_rom(Path::new(filename));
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
                Event::GamepadButtonDown { button: Button::Start, .. }
                    if !app.paused && app.game.as_ref().is_some_and(Game::waits_for_start) =>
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
                _ => None,
            };
            match request {
                Some(Request::Play) if app.game.is_some() => app.paused = false,
                Some(Request::Restart) => {
                    let playing = app.settings.playing();
                    match app.game.as_mut().map(|game| game.set_match(playing)) {
                        Some(Ok(())) => app.paused = false,
                        Some(Err(error)) => app.menu.message = error.to_string(),
                        None => {}
                    }
                }
                Some(Request::Play) | None => {}
                Some(Request::ChooseRom) => {
                    let filters = [DialogFileFilter { name: "ROM set", pattern: "zip" }];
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
            Ok(Ok(paths)) => paths.first().into_iter().for_each(|path| app.open_rom(path)),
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
            (texture, picture) = screen(view)?;
        }
        let playing = app.settings.playing();
        if !app.paused
            && let Some(game) = &mut app.game
            && game.playing() != playing
            && let Err(error) = game.set_match(playing)
        {
            app.menu.message = error.to_string();
            app.game = None;
            app.pause();
        }
        while pending >= frame {
            pending -= frame;
            let inputs = app.inputs(&events);
            let Some(game) = &mut app.game else { break };
            if let Err(error) = game.step(inputs) {
                app.menu.message = error.to_string();
                app.game = None;
                app.pause();
                break;
            }
            changed = true;
            let samples = game.take_samples();
            if let Some(speaker) = &mut speaker {
                speaker.play(&samples, app.settings.volume);
            }
        }
        if let Some(game) = app.game.as_ref().filter(|_| changed) {
            game.draw(view, &mut picture)?;
        }
        app.draw(&mut canvas, &mut texture, &picture)?;
        // Some systems do not wait for the monitor, for example with the window hidden.
        let spent = before.elapsed();
        if spent < Duration::from_millis(3) {
            std::thread::sleep(Duration::from_millis(4) - spent);
        }
    }
}
