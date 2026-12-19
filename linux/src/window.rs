//! What the application window shows and what using it changes, apart from any window: the
//! controls of the Mac app's panel, drawn with egui so they look and work the same on every
//! desktop. `glowbar app` puts this in a window.
//!
//! Nothing here is told apart by color alone: the selected effect and color have a bright
//! outline, the colors carry their names, and the status line has a filled or hollow dot.
//!
//! The panel is the same size whatever it shows, so the window can be made to fit it once,
//! before it opens: a window can't be relied on to change size afterwards on Wayland.

use egui::{
    Align, Button, Color32, Context, Frame, Grid, Layout, RawInput, RichText, ScrollArea, Sense, Slider, Stroke, TextEdit, TextStyle, Ui,
    Vec2, vec2,
};

use crate::menu::COLOR_PRESETS;
use crate::protocol::{BRIGHTNESS_PERCENT, Effect, LightingSettings, Rgb};

/// Something the window is asked to do, beyond showing the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// [`Panel::settings`] changed: save them.
    Changed,
    /// Send the settings to the monitor again, though nothing changed.
    SendAgain,
    /// Stop Glowbar altogether: this window and the background service.
    Quit,
}

/// The window's contents and the state behind them.
pub struct Panel {
    pub settings: LightingSettings,
    pub monitor_connected: bool,
    /// What stands between these settings and the light bar, when something does.
    pub problem: Option<String>,
    /// The hex field's text while it's being typed in.
    hex: String,
}

/// How wide the panel is, in points: room for four effect buttons in a row, the longest
/// name among them on one line.
pub const WIDTH: f32 = 440.0;
const GAP: f32 = 6.0;
const EFFECT_BUTTON: Vec2 = vec2((WIDTH - 3.0 * GAP) / 4.0, 32.0);
/// What the line under the status says while nothing is wrong.
const HINT: &str = "Closing this window leaves Glowbar running in the background.";
/// How many lines are kept under the status for a problem to be spelled out in.
const NOTICE_LINES: f32 = 2.0;

/// How big the panel is, in points, for making a window to fit it.
pub fn size() -> Vec2 {
    let context = Context::default();
    let mut panel = Panel::new(LightingSettings::new(Effect::StaticColor));
    let mut size = Vec2::ZERO;
    // The first pass finds how wide each grid's columns are, and the second lays out with it.
    for _ in 0..2 {
        let mut output = context.run_ui(RawInput::default(), |ui| size = panel.show(ui).1);
        // Nothing is drawn here, so the font texture this made is nobody's to upload.
        output.textures_delta.clear();
    }
    size
}

fn hex(color: Rgb) -> String {
    format!("{:02X}{:02X}{:02X}", color.red, color.green, color.blue)
}

fn color32(color: Rgb) -> Color32 {
    Color32::from_rgb(color.red, color.green, color.blue)
}

impl Panel {
    pub fn new(settings: LightingSettings) -> Panel {
        Panel { settings, monitor_connected: false, problem: None, hex: hex(settings.color) }
    }

    /// Draws the panel and applies what was clicked to [`Panel::settings`]. Returns what that
    /// asks of the window, if anything.
    pub fn ui(&mut self, ui: &mut Ui) -> Option<Request> {
        self.show(ui).0
    }

    /// [`Panel::ui`], and how much room the panel took with its margins.
    fn show(&mut self, ui: &mut Ui) -> (Option<Request>, Vec2) {
        let shown = Frame::central_panel(ui.style()).show(ui, |ui| self.contents(ui));
        (shown.inner, shown.response.rect.size())
    }

    fn contents(&mut self, ui: &mut Ui) -> Option<Request> {
        let before = self.settings;
        let mut request = None;
        let outline = Stroke::new(2.0, ui.visuals().strong_text_color());
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        // As wide as the rows of buttons, so a long line wraps there and the window fits it.
        ui.set_max_width(WIDTH);

        ui.horizontal(|ui| {
            // A dot beside the words: filled when a monitor is connected, hollow when not.
            let (dot, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
            let color = ui.visuals().strong_text_color();
            if self.monitor_connected {
                ui.painter().circle_filled(dot.center(), 5.0, color);
            } else {
                ui.painter().circle_stroke(dot.center(), 4.5, Stroke::new(1.5, color));
            }
            ui.label(RichText::new(if self.monitor_connected { "Monitor connected" } else { "No monitor connected" }).strong());
        });
        // A problem takes the hint's place, in room that's there either way. One too long
        // for the room scrolls in it.
        let lines = NOTICE_LINES * ui.text_style_height(&TextStyle::Body);
        ScrollArea::vertical().max_height(lines).min_scrolled_height(lines).auto_shrink(false).show(ui, |ui| match &self.problem {
            // Brighter than the hint, so it isn't taken for one.
            Some(problem) => ui.label(RichText::new(problem).strong()),
            None => ui.label(RichText::new(HINT).weak()),
        });
        ui.separator();

        ui.label(RichText::new("Effect").strong());
        Grid::new("effects").spacing(vec2(GAP, GAP)).show(ui, |ui| {
            for (index, effect) in Effect::ALL.into_iter().enumerate() {
                let selected = self.settings.effect == effect;
                let mut button = Button::new(effect.display_name()).selected(selected).min_size(EFFECT_BUTTON);
                if selected {
                    button = button.stroke(outline);
                }
                if ui.add(button).clicked() {
                    self.settings.effect = effect;
                }
                if index % 4 == 3 {
                    ui.end_row();
                }
            }
        });
        ui.separator();

        let effect = self.settings.effect;
        ui.add_enabled_ui(effect.uses_color(), |ui| {
            ui.label(RichText::new("Color").strong());
            Grid::new("colors").spacing(vec2(GAP, GAP)).show(ui, |ui| {
                for (index, (name, color)) in COLOR_PRESETS.into_iter().enumerate() {
                    // The name is written on the color, in whichever of black and white
                    // stands out against it.
                    let bright = u32::from(color.red) * 3 + u32::from(color.green) * 6 + u32::from(color.blue) > 1280;
                    let text = RichText::new(name).color(if bright { Color32::BLACK } else { Color32::WHITE });
                    let selected = self.settings.color == color;
                    let mut button =
                        Button::new(text).selected(selected).fill(color32(color)).min_size(vec2((WIDTH - 2.0 * GAP) / 3.0, 28.0));
                    if selected {
                        button = button.stroke(outline);
                    }
                    if ui.add(button).clicked() {
                        self.settings.color = color;
                    }
                    if index % 3 == 2 {
                        ui.end_row();
                    }
                }
            });
            ui.horizontal(|ui| {
                let label = ui.label("Any color");
                let Rgb { red, green, blue } = self.settings.color;
                let mut picked = [red, green, blue];
                if ui.color_edit_button_srgb(&mut picked).labelled_by(label.id).changed() {
                    self.settings.color = Rgb { red: picked[0], green: picked[1], blue: picked[2] };
                }
                let label = ui.label("Hex");
                let field = ui.add(TextEdit::singleline(&mut self.hex).desired_width(64.0).char_limit(7)).labelled_by(label.id);
                if field.changed() {
                    // Applied as soon as it reads as a color; half-typed text changes nothing.
                    if let Some(color) = Rgb::from_hex(&self.hex) {
                        self.settings.color = color;
                    }
                } else if !field.has_focus() {
                    self.hex = hex(self.settings.color);
                }
            });
        });
        ui.separator();

        Grid::new("levels").num_columns(2).spacing(vec2(12.0, 8.0)).show(ui, |ui| {
            ui.spacing_mut().slider_width = 280.0;
            let label = ui.add_enabled_ui(effect.uses_speed(), |ui| ui.label(RichText::new("Speed").strong())).inner;
            let speed = Slider::new(&mut self.settings.speed, LightingSettings::SPEED_MIN..=LightingSettings::SPEED_MAX);
            ui.add_enabled(effect.uses_speed(), speed).labelled_by(label.id).on_hover_text("1 is the slowest, 6 the fastest");
            ui.end_row();

            let label = ui.add_enabled_ui(effect.uses_brightness(), |ui| ui.label(RichText::new("Brightness").strong())).inner;
            let percent = |level: f64, _| format!("{}%", BRIGHTNESS_PERCENT[(level as usize).clamp(1, BRIGHTNESS_PERCENT.len()) - 1]);
            let brightness =
                Slider::new(&mut self.settings.brightness, LightingSettings::BRIGHTNESS_MIN..=LightingSettings::BRIGHTNESS_MAX)
                    .custom_formatter(percent);
            ui.add_enabled(effect.uses_brightness(), brightness).labelled_by(label.id);
            ui.end_row();
        });
        ui.separator();

        ui.horizontal(|ui| {
            if ui.button("Send Again").on_hover_text("Send these settings to the monitor again").clicked() {
                request = Some(Request::SendAgain);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Quit Glowbar").on_hover_text("Close this window and stop Glowbar in the background too (Ctrl+Q)").clicked() {
                    request = Some(Request::Quit);
                }
            });
        });

        if request.is_none() && self.settings != before {
            request = Some(Request::Changed);
        }
        request
    }
}
