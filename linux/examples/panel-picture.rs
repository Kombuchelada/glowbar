//! Draws the window's panel into a picture, with the window's own drawing code and no
//! display: `scripts/linux-window-pictures.sh` makes the screenshots in `docs/images` with it.
//!
//!   cargo run --example panel-picture -- <light|dark> <scale> <out.ppm>
//!
//! The panel is shown as it is with a monitor connected and nothing wrong, on Static in red.
use std::io::Write;

use egui::{Color32, Context, RawInput, Rect, Theme, ViewportId, pos2};
use glowbar::protocol::{Effect, LightingSettings, Rgb};
use glowbar::raster::{self, Canvas, Textures};
use glowbar::window::{self, Panel};

fn main() -> Result<(), String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [theme, scale, out] = arguments.as_slice() else {
        return Err("usage: panel-picture <light|dark> <scale> <out.ppm>".into());
    };
    let theme = match theme.as_str() {
        "light" => Theme::Light,
        "dark" => Theme::Dark,
        other => return Err(format!("{other} is neither light nor dark")),
    };
    let scale: f32 = scale.parse().map_err(|_| format!("{scale} isn't a scale"))?;

    let mut panel =
        Panel::new(LightingSettings { color: Rgb { red: 0xFF, green: 0, blue: 0 }, ..LightingSettings::new(Effect::StaticColor) });
    panel.monitor_connected = true;

    let size = window::size();
    let (width, height) = ((size.x * scale).round() as usize, (size.y * scale).round() as usize);
    let mut pixels = vec![0; width * height];
    let context = Context::default();
    context.set_theme(theme);
    let mut textures = Textures::default();
    // Twice: the panel asks for its typeface in the first pass and has it in the second.
    for _ in 0..2 {
        let mut input = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)), ..Default::default() };
        input.viewports.entry(ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
        let mut output = context.run_ui(input, |ui| {
            panel.ui(ui);
        });
        textures.update(&mut output.textures_delta);
        let primitives = context.tessellate(output.shapes, output.pixels_per_point);
        raster::paint(&mut Canvas { width, height, pixels: &mut pixels }, Color32::BLACK, &primitives, &textures, output.pixels_per_point);
    }

    let mut picture = format!("P6\n{width} {height}\n255\n").into_bytes();
    picture.extend(pixels.iter().flat_map(|pixel| [(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8]));
    std::fs::File::create(out).and_then(|mut file| file.write_all(&picture)).map_err(|error| format!("{out}: {error}"))
}
