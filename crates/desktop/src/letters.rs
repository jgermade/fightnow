//! The letters of the menu: Inter, drawn at the size of the window.

use crate::menu::{SIZE, Side, Style, Text};
use fontdue::{Font, FontSettings};
use sdl3::{
    pixels::{Color, PixelFormat},
    render::{BlendMode, FRect, Texture, TextureCreator, WindowCanvas},
    video::WindowContext,
};
use std::collections::HashMap;

const MEDIUM: &[u8] = include_bytes!("../assets/Inter-Medium.ttf");
const BOLD: &[u8] = include_bytes!("../assets/Inter-Bold.ttf");

const TEXT: Color = Color::RGB(245, 246, 255);
const BRIGHT: Color = Color::RGB(255, 210, 31);
const FAINT: Color = Color::RGB(160, 184, 245);
const BAR: Color = Color::RGB(36, 86, 208);
const SHADE: Color = Color::RGBA(8, 12, 40, 200);

/// What the menu takes for each letter. Most of them are narrower than that.
/// So, the menu is as the window is at first, 4:3.
const CELL: (f32, f32) = (8.0, 72.0 / 7.0);
const HEIGHT: f32 = 9.5;
/// Of a capital letter, for each point of its size.
const CAPITAL: f32 = 0.727;
/// Where what is under the picture starts, when only an option is seen.
const BAR_ROW: f32 = 21.0;

fn font(data: &[u8]) -> Result<Font, String> {
    Font::from_bytes(data, FontSettings::default()).map_err(Into::into)
}

/// How wide a text is.
fn width(font: &Font, text: &str, size: f32) -> f32 {
    text.chars().map(|letter| font.metrics(letter, size).advance_width).sum()
}

/// A letter as a picture, and where it goes from the line and the end of the one before it.
struct Glyph<'a> {
    texture: Option<Texture<'a>>,
    place: FRect,
    advance: f32,
}

/// What draws the menu.
pub struct Letters<'a> {
    creator: &'a TextureCreator<WindowContext>,
    medium: Font,
    bold: Font,
    /// Those of a size of the window, by the letter and whether it is of a title.
    glyphs: HashMap<(char, bool), Glyph<'a>>,
    scale: f32,
}

impl<'a> Letters<'a> {
    pub fn new(creator: &'a TextureCreator<WindowContext>) -> Result<Self, String> {
        let (medium, bold) = (font(MEDIUM)?, font(BOLD)?);
        Ok(Self { creator, medium, bold, glyphs: HashMap::new(), scale: 0.0 })
    }

    /// Draws the menu in the middle of the window.
    pub fn draw(
        &mut self,
        canvas: &mut WindowCanvas,
        texts: &[Text],
        is_bar: bool,
    ) -> Result<(), crate::Failure> {
        let (width, height) = canvas.output_size()?;
        let (width, height) = (width as f32, height as f32);
        let size = (CELL.0 * SIZE.0 as f32, CELL.1 * SIZE.1 as f32);
        let scale = (width / size.0).min(height / size.1);
        if scale != self.scale {
            self.glyphs.clear();
            self.scale = scale;
        }
        let start = ((width - size.0 * scale) / 2.0, (height - size.1 * scale) / 2.0);
        if is_bar {
            canvas.set_blend_mode(BlendMode::Blend);
            canvas.set_draw_color(SHADE);
            let top = start.1 + CELL.1 * BAR_ROW * scale;
            canvas.fill_rect(FRect::new(0.0, top, width, height - top))?;
        }
        for text in texts {
            self.text(canvas, text, start)?;
        }
        Ok(())
    }

    fn text(
        &mut self,
        canvas: &mut WindowCanvas,
        text: &Text,
        start: (f32, f32),
    ) -> Result<(), crate::Failure> {
        let scale = self.scale;
        let is_title = text.style == Style::Title;
        let times = if is_title { 2.0 } else { 1.0 };
        let size = HEIGHT * times * scale;
        let font = if is_title { &self.bold } else { &self.medium };
        let wide = width(font, &text.text, size);
        let left = start.0 + CELL.0 * text.at.0 as f32 * scale;
        let letters = text.text.chars().count();
        let cell = CELL.0 * scale;
        let mut x = match text.side {
            Side::Left => left,
            // Of an odd number of letters, without the half one.
            Side::Middle => left + cell * times * (letters / 2) as f32 - wide / 2.0,
            Side::Right => left + cell * times * letters as f32 - wide,
            Side::Screen => start.0 + (cell * SIZE.0 as f32 - wide) / 2.0,
        };
        let middle = start.1 + CELL.1 * (text.at.1 as f32 + times / 2.0) * scale;
        let line = (middle + size * CAPITAL / 2.0).round();
        if text.style == Style::Chosen {
            canvas.set_draw_color(BAR);
            let (side, tall) = (5.0 * scale, 16.0 * scale);
            canvas.fill_rect(FRect::new(x - side, middle - tall / 2.0, wide + 2.0 * side, tall))?;
        }
        let color = match text.style {
            Style::Title | Style::Normal | Style::Chosen => TEXT,
            Style::Bright => BRIGHT,
            Style::Faint => FAINT,
        };
        for letter in text.text.chars() {
            let glyph = self.glyph(letter, is_title, size)?;
            if let Some(texture) = &mut glyph.texture {
                texture.set_color_mod(color.r, color.g, color.b);
                let FRect { x: left, y: top, w, h } = glyph.place;
                canvas.copy(texture, None, FRect::new((x + left).round(), line + top, w, h))?;
            }
            x += glyph.advance;
        }
        Ok(())
    }

    fn glyph(
        &mut self,
        letter: char,
        is_title: bool,
        size: f32,
    ) -> Result<&mut Glyph<'a>, crate::Failure> {
        let key = (letter, is_title);
        if !self.glyphs.contains_key(&key) {
            let font = if is_title { &self.bold } else { &self.medium };
            let (metrics, points) = font.rasterize(letter, size);
            let (w, h) = (metrics.width, metrics.height);
            let texture = if points.is_empty() {
                None
            } else {
                let picture: Vec<u8> =
                    points.into_iter().flat_map(|point| [255, 255, 255, point]).collect();
                let format = PixelFormat::RGBA32;
                let mut texture = self.creator.create_texture_static(format, w as u32, h as u32)?;
                texture.update(None, &picture, w * 4)?;
                texture.set_blend_mode(BlendMode::Blend);
                Some(texture)
            };
            let top = -(metrics.ymin as f32 + h as f32);
            let place = FRect::new(metrics.xmin as f32, top, w as f32, h as f32);
            self.glyphs.insert(key, Glyph { texture, place, advance: metrics.advance_width });
        }
        Ok(self.glyphs.get_mut(&key).expect("it was just there"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_fit_in_what_the_menu_takes_for_them() {
        let (medium, bold) = (font(MEDIUM).unwrap(), font(BOLD).unwrap());
        let words = [
            "Choose another ROM set",
            "M. Bison's",
            "SUPER STREET FIGHTER",
            "0123456789",
            "Press the new button. Esc: leave it",
            "¿Dónde está el año?",
            "Mode: MMMM",
        ];
        for word in words {
            let cells = CELL.0 * word.chars().count() as f32;
            for font in [&medium, &bold] {
                assert!(width(font, word, HEIGHT) <= cells, "{word}");
            }
        }
    }

    #[test]
    fn has_the_letters_that_are_needed() {
        for font in [MEDIUM, BOLD].map(|data| font(data).unwrap()) {
            for letter in "AZaz09.,:'/_-áéíóúñç¿¡‹›↑↓".chars() {
                assert_ne!(font.lookup_glyph_index(letter), 0, "{letter}");
            }
        }
    }
}
