//! How the window looks: its typeface, its icons, and its colors on a dark and on a light
//! desktop. The typeface is Inter and the icons are Lucide's, both cut down to what the
//! window shows by `scripts/linux-fonts.sh` and built into the program, so the window is the
//! same on every desktop.

use std::sync::Arc;

use egui::epaint::text::VariationCoords;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Galley, Id, Stroke, TextStyle, Theme, Ui};

const INTER: &[u8] = include_bytes!("../fonts/inter.ttf");
const ICONS: &[u8] = include_bytes!("../fonts/icons.ttf");

/// The icons in `linux/fonts/icons.ttf`, in the order `scripts/linux-fonts.sh` lists them.
pub mod icon {
    pub const PULSE: char = '\u{E000}';
    pub const FLASH: char = '\u{E001}';
    pub const COLOR_CYCLE: char = '\u{E002}';
    pub const SCANNER: char = '\u{E003}';
    pub const EXPAND: char = '\u{E004}';
    pub const WAVE: char = '\u{E005}';
    pub const STAR_SLIDE: char = '\u{E006}';
    pub const METEOR: char = '\u{E007}';
    pub const SHAKING: char = '\u{E008}';
    pub const RECOVER: char = '\u{E009}';
    pub const DOUBLE_METEOR: char = '\u{E00A}';
    pub const COLOR_STACK: char = '\u{E00B}';
    pub const COLOR_RAIN: char = '\u{E00C}';
    pub const OFF: char = '\u{E00D}';
    pub const SEND_AGAIN: char = '\u{E00E}';
    pub const SLOW: char = '\u{E00F}';
    pub const FAST: char = '\u{E010}';
    pub const DIM: char = '\u{E011}';
    pub const BRIGHT: char = '\u{E012}';
}

/// How heavy a line of text is drawn, on Inter's scale from 400 (regular) to 700 (bold).
pub mod weight {
    pub const REGULAR: f32 = 400.0;
    pub const MEDIUM: f32 = 510.0;
    pub const SEMIBOLD: f32 = 620.0;
}

/// The window's colors.
#[derive(Debug, Clone, Copy)]
pub struct Colors {
    pub background: Color32,
    pub text: Color32,
    /// Text that explains, beside text that names.
    pub secondary: Color32,
    /// A button that isn't the chosen one, and the same with the pointer over it.
    pub tile: Color32,
    pub tile_hovered: Color32,
    /// The chosen button, and what's written on it.
    pub accent: Color32,
    pub on_accent: Color32,
    pub line: Color32,
    /// A slider's rail, the marks along it, and its handle with the edge around it.
    pub rail: Color32,
    pub mark: Color32,
    pub handle: Color32,
    pub handle_edge: Color32,
    /// The status dot when a monitor is connected. The dot is also filled then, and hollow
    /// when there's none.
    pub connected: Color32,
    /// Where text is typed.
    field: Color32,
    /// What pops up over the window: the color picker and the hover texts.
    raised: Color32,
}

/// The colors for a dark desktop or a light one.
pub fn colors(dark: bool) -> Colors {
    if dark {
        Colors {
            background: Color32::from_rgb(30, 30, 32),
            text: Color32::from_rgb(242, 242, 245),
            secondary: Color32::from_rgb(152, 152, 159),
            tile: Color32::from_white_alpha(17),
            tile_hovered: Color32::from_white_alpha(32),
            accent: Color32::from_rgb(84, 118, 248),
            on_accent: Color32::WHITE,
            line: Color32::from_white_alpha(28),
            rail: Color32::from_white_alpha(38),
            mark: Color32::from_white_alpha(72),
            handle: Color32::from_rgb(214, 214, 219),
            handle_edge: Color32::from_black_alpha(90),
            connected: Color32::from_rgb(50, 215, 95),
            field: Color32::from_rgb(20, 20, 22),
            raised: Color32::from_rgb(44, 44, 47),
        }
    } else {
        Colors {
            background: Color32::from_rgb(246, 246, 248),
            text: Color32::from_rgb(28, 28, 30),
            secondary: Color32::from_rgb(108, 108, 115),
            tile: Color32::from_black_alpha(14),
            tile_hovered: Color32::from_black_alpha(28),
            accent: Color32::from_rgb(52, 100, 240),
            on_accent: Color32::WHITE,
            line: Color32::from_black_alpha(30),
            rail: Color32::from_black_alpha(34),
            mark: Color32::from_black_alpha(70),
            handle: Color32::WHITE,
            handle_edge: Color32::from_black_alpha(80),
            connected: Color32::from_rgb(30, 160, 70),
            field: Color32::WHITE,
            raised: Color32::WHITE,
        }
    }
}

/// The colors of the desktop this is being drawn for.
pub fn colors_of(ui: &Ui) -> Colors {
    colors(ui.visuals().dark_mode)
}

/// Gives a window's context the typeface, the icons and the colors, once. The typeface
/// arrives with the next pass, so a window calls this before it draws anything.
pub fn apply(context: &Context) {
    let applied = Id::unique("glowbar's look");
    if context.data(|data| data.get_temp::<bool>(applied)).unwrap_or(false) {
        return;
    }
    context.data_mut(|data| data.insert_temp(applied, true));

    // egui's own fonts stay behind these two, for a letter Inter was cut down without.
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("Inter".to_owned(), Arc::new(FontData::from_static(INTER)));
    fonts.font_data.insert("Glowbar icons".to_owned(), Arc::new(FontData::from_static(ICONS)));
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, "Inter".to_owned());
    proportional.insert(1, "Glowbar icons".to_owned());
    context.set_fonts(fonts);

    for theme in [Theme::Dark, Theme::Light] {
        let colors = colors(theme == Theme::Dark);
        context.style_mut_of(theme, |style| {
            style.text_styles = [
                (TextStyle::Heading, FontId::proportional(14.0)),
                (TextStyle::Body, FontId::proportional(13.0)),
                (TextStyle::Button, FontId::proportional(13.0)),
                (TextStyle::Small, FontId::proportional(11.5)),
                (TextStyle::Monospace, FontId::monospace(12.5)),
            ]
            .into();
            let visuals = &mut style.visuals;
            visuals.panel_fill = colors.background;
            visuals.window_fill = colors.raised;
            visuals.window_stroke = Stroke::new(1.0, colors.line);
            visuals.window_corner_radius = CornerRadius::same(10);
            visuals.menu_corner_radius = CornerRadius::same(8);
            visuals.extreme_bg_color = colors.field;
            visuals.text_edit_bg_color = Some(colors.field);
            visuals.selection.bg_fill = colors.accent.gamma_multiply(0.55);
            visuals.selection.stroke = Stroke::new(1.5, colors.accent);
            visuals.disabled_alpha = 0.38;
            let widgets = &mut visuals.widgets;
            widgets.noninteractive.fg_stroke.color = colors.text;
            widgets.noninteractive.bg_stroke = Stroke::new(1.0, colors.line);
            for state in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active, &mut widgets.open] {
                state.fg_stroke.color = colors.text;
                state.bg_stroke = Stroke::new(1.0, colors.line);
                state.corner_radius = CornerRadius::same(6);
                state.expansion = 0.0;
            }
            widgets.inactive.bg_fill = colors.tile;
            widgets.inactive.weak_bg_fill = colors.tile;
            widgets.hovered.bg_fill = colors.tile_hovered;
            widgets.hovered.weak_bg_fill = colors.tile_hovered;
            widgets.active.bg_fill = colors.tile_hovered;
            widgets.active.weak_bg_fill = colors.tile_hovered;
        });
    }
}

/// A line of text set for drawing, in the window's typeface at this size and weight.
pub fn line(ui: &Ui, text: &str, size: f32, weight: f32, color: Color32) -> Arc<Galley> {
    let format =
        TextFormat { font_id: FontId::proportional(size), color, coords: VariationCoords::new([(b"wght", weight)]), ..Default::default() };
    ui.painter().layout_job(LayoutJob::single_section(text.to_owned(), format))
}
