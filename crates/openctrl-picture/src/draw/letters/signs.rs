//! What a single letter looks like.

use super::ColoredSign;
use cosmic_text::fontdb::ID;
use cosmic_text::{
    CacheKey, CacheKeyFlags, Command, FontSystem, LayoutGlyph, SwashCache, SwashContent, SwashImage,
};
use openctrl_core::editor::Area;
use std::collections::HashMap;
use std::sync::Arc;
use tiny_skia::{ColorU8, IntSize, Path, PathBuilder, Pixmap};

/// The size at which an outline is taken out of the font. It is made bigger or smaller later, and nothing of it is rounded.
const FINE: f32 = 512.0;
/// Emoji are pictures in some fonts, with this many pixels at most. In others they are outlines with colors.
const PICTURE: f32 = 160.0;
const COLORED_OUTLINE: f32 = 320.0;
/// More than any picture needs, and little enough for the memory.
const KEPT: usize = 5_000;

#[derive(Clone)]
pub enum Sign {
    /// In a size of 1, from where the letter stands on its line.
    Outline(Arc<Path>),
    Colored(ColoredSign),
    /// A blank, or a letter that no font has.
    Nothing,
}

pub struct Signs {
    scaler: SwashCache,
    known: HashMap<CacheKey, Sign>,
    /// The size for the colored pictures of a font, if it has any.
    colored: HashMap<ID, Option<f32>>,
}

impl Default for Signs {
    fn default() -> Signs {
        Signs {
            scaler: SwashCache::new(),
            known: HashMap::new(),
            colored: HashMap::new(),
        }
    }
}

impl Signs {
    pub fn of(&mut self, system: &mut FontSystem, letter: &LayoutGlyph) -> Sign {
        // Fitting letters to the pixels of one size would move them in every other.
        let flags = letter.cache_key_flags | CacheKeyFlags::DISABLE_HINTING;
        let (key, ..) = CacheKey::new(
            letter.font_id,
            letter.glyph_id,
            FINE,
            (0.0, 0.0),
            letter.font_weight,
            flags,
        );
        if let Some(sign) = self.known.get(&key) {
            return sign.clone();
        }
        let sign = self.read(system, key);
        if self.known.len() >= KEPT {
            self.known.clear();
        }
        self.known.insert(key, sign.clone());
        sign
    }

    fn read(&mut self, system: &mut FontSystem, key: CacheKey) -> Sign {
        if let Some(size) = self.colored(system, key) {
            let key = CacheKey {
                font_size_bits: size.to_bits(),
                // A slanted face looks as if it fell over.
                flags: key.flags - CacheKeyFlags::FAKE_ITALIC,
                ..key
            };
            let image = self.scaler.get_image_uncached(system, key);
            if let Some(sign) = image.and_then(|image| colored(image, size)) {
                return Sign::Colored(sign);
            }
        }
        let commands = self.scaler.get_outline_commands_uncached(system, key);
        let path = commands.and_then(|commands| outline(&commands));
        path.map_or(Sign::Nothing, |path| Sign::Outline(Arc::new(path)))
    }

    fn colored(&mut self, system: &mut FontSystem, key: CacheKey) -> Option<f32> {
        *self.colored.entry(key.font_id).or_insert_with(|| {
            let font = system.get_font(key.font_id, key.font_weight)?;
            let font = font.as_swash();
            let pictures = font.color_strikes().next().map(|_| PICTURE);
            pictures.or_else(|| font.color_palettes().next().map(|_| COLORED_OUTLINE))
        })
    }
}

fn outline(commands: &[Command]) -> Option<Path> {
    let mut path = PathBuilder::new();
    // In a font, up is more.
    let (x, y) = (|x: f32| x / FINE, |y: f32| -y / FINE);
    for command in commands {
        match command {
            Command::MoveTo(to) => path.move_to(x(to.x), y(to.y)),
            Command::LineTo(to) => path.line_to(x(to.x), y(to.y)),
            Command::QuadTo(by, to) => path.quad_to(x(by.x), y(by.y), x(to.x), y(to.y)),
            Command::CurveTo(one, two, to) => {
                path.cubic_to(x(one.x), y(one.y), x(two.x), y(two.y), x(to.x), y(to.y));
            }
            Command::Close => path.close(),
        }
    }
    path.finish()
}

/// Nothing if it has no colors of its own.
fn colored(image: SwashImage, size: f32) -> Option<ColoredSign> {
    if image.content != SwashContent::Color {
        return None;
    }
    let place = image.placement;
    let mut data = image.data;
    for pixel in data.as_chunks_mut::<4>().0 {
        let color = ColorU8::from_rgba(pixel[0], pixel[1], pixel[2], pixel[3]).premultiply();
        pixel.copy_from_slice(&[color.red(), color.green(), color.blue(), color.alpha()]);
    }
    let pixels = Pixmap::from_vec(data, IntSize::from_wh(place.width, place.height)?)?;
    Some(ColoredSign {
        pixels: Arc::new(pixels),
        area: Area {
            x: place.left as f32 / size,
            y: -place.top as f32 / size,
            width: place.width as f32 / size,
            height: place.height as f32 / size,
        },
    })
}
