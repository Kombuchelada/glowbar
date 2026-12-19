//! What the application window shows and what using it changes, apart from any window: the
//! controls of the Mac app's panel, laid out the way that panel is and drawn with egui so
//! they look and work the same on every desktop. `glowbar app` puts this in a window.
//!
//! Nothing here is told apart by hue alone: the chosen effect is the one filled tile, the
//! chosen color has a ring around it and every color its name under it, and the status dot
//! is filled or hollow.
//!
//! The panel is the same size whatever it shows, so the window can be made to fit it once,
//! before it opens: a window can't be relied on to change size afterwards on Wayland.

use egui::accesskit::{Action, ActionData, Role};
use egui::{
    Align, Align2, Color32, Context, EventFilter, Frame, Key, Label, Layout, Margin, Mesh, Pos2, RawInput, Rect, Response, RichText,
    ScrollArea, Sense, Shape, Stroke, StrokeKind, TextEdit, TextStyle, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use crate::look::{self, Colors, icon, weight};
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

/// How wide the panel's contents are, in points: four effect tiles and the gaps between.
pub const WIDTH: f32 = 344.0;
const MARGIN: f32 = 16.0;
const GAP: f32 = 6.0;
const TILE: Vec2 = vec2((WIDTH - 3.0 * GAP) / 4.0, 52.0);
/// A color: its disc, and its name under it.
const SWATCH: Vec2 = vec2(WIDTH / 9.0, 46.0);
const DISC: f32 = 11.0;
/// The strip of hues, and the handle that travels along it.
const STRIP: f32 = 18.0;
const ROW: f32 = 24.0;
const SMALL: f32 = 11.5;
/// What the line under the status says while nothing is wrong.
const HINT: &str = "Closing this window leaves Glowbar running in the background.";
/// How many lines are kept under the status for a problem to be spelled out in, and under
/// the effects for the chosen one to be described in.
const NOTICE_LINES: f32 = 2.0;
const LINE: f32 = 15.0;

/// How big the panel is, in points, for making a window to fit it.
pub fn size() -> Vec2 {
    let context = Context::default();
    look::apply(&context);
    let mut panel = Panel::new(LightingSettings::new(Effect::StaticColor));
    let mut size = Vec2::ZERO;
    // The typeface arrives with the second pass.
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

/// The fully saturated color at this place around the color wheel, 0 to 1.
fn color_of_hue(hue: f32) -> Rgb {
    let sixth = hue.rem_euclid(1.0) * 6.0;
    let rising = (sixth.fract() * 255.0).round() as u8;
    let falling = 255 - rising;
    let (red, green, blue) = match sixth as u8 {
        0 => (255, rising, 0),
        1 => (falling, 255, 0),
        2 => (0, 255, rising),
        3 => (0, falling, 255),
        4 => (rising, 0, 255),
        _ => (255, 0, falling),
    };
    Rgb { red, green, blue }
}

/// Where a color is around the color wheel, 0 to 1, when it's one the strip of hues can
/// show: white and the pastels aren't on it.
fn hue_of_color(color: Rgb) -> Option<f32> {
    let [red, green, blue] = [color.red, color.green, color.blue].map(f32::from);
    let (most, least) = (red.max(green).max(blue), red.min(green).min(blue));
    let spread = most - least;
    if most <= 0.95 * 255.0 || spread <= 0.95 * most {
        return None;
    }
    let sixths = if most == red {
        ((green - blue) / spread).rem_euclid(6.0)
    } else if most == green {
        (blue - red) / spread + 2.0
    } else {
        (red - green) / spread + 4.0
    };
    Some(sixths / 6.0)
}

/// The Mac panel's names for the effects, short enough for a tile.
fn short_name(effect: Effect) -> &'static str {
    match effect {
        Effect::DoubleFlash => "2× Flash",
        Effect::DoubleMeteor => "2× Meteor",
        Effect::ColorCycle => "Cycle",
        other => other.display_name(),
    }
}

/// What an effect does, in a line.
fn summary(effect: Effect) -> &'static str {
    match effect {
        Effect::StaticColor => "Solid color.",
        Effect::Pulse => "Fades in and out.",
        Effect::Flash => "Blinks once per cycle.",
        Effect::DoubleFlash => "Blinks twice per cycle.",
        Effect::ColorCycle => "Steps through the rainbow.",
        Effect::Scanner => "A block slides back and forth over a solid bar; colors change each pass.",
        Effect::Expand => "A block grows from the center to fill the bar, then shrinks; colors change.",
        Effect::RainbowWave => "Rainbow colors flow left and right while the brightness rises and falls.",
        Effect::StarSlide => "A single light runs along the strip.",
        Effect::Meteor => "A light with a fading tail sweeps along the strip.",
        Effect::Shaking => "A block of light bounces back and forth.",
        Effect::Recover => "Rainbow colors wipe across and fill the strip.",
        Effect::DoubleMeteor => "Two meteors start at the ends and cross in the middle.",
        Effect::ColorStack => "Rainbow lights drop in and pile up.",
        Effect::ColorRain => "Rainbow dots scroll along the strip.",
        Effect::Off => "Lights off.",
    }
}

/// Text in the window's typeface, for a label.
fn text(text: &str, size: f32, weight: f32, color: Color32) -> RichText {
    RichText::new(text).size(size).variation(b"wght", weight).color(color)
}

/// Sets aside a box of this size and returns somewhere to lay things out in it, from the
/// left with everything centered on its height, or from the top.
fn boxed(ui: &mut Ui, size: Vec2, layout: Layout) -> Ui {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.new_child(UiBuilder::new().max_rect(rect).layout(layout))
}

fn row(ui: &mut Ui, height: f32) -> Ui {
    let mut row = boxed(ui, vec2(WIDTH, height), Layout::left_to_right(Align::Center));
    row.spacing_mut().item_spacing = Vec2::ZERO;
    row
}

fn divider(ui: &mut Ui, colors: &Colors) {
    ui.add_space(12.0);
    let (rect, _) = ui.allocate_exact_size(vec2(WIDTH, 1.0), Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, colors.line));
    ui.add_space(12.0);
}

/// Draws a line of text with its middle at `center`.
fn centered(ui: &Ui, center: Pos2, line: &str, size: f32, weight: f32, color: Color32) {
    let galley = look::line(ui, line, size, weight, color);
    ui.painter().galley(center - galley.size() / 2.0, galley, color);
}

fn draw_icon(ui: &Ui, center: Pos2, icon: char, size: f32, color: Color32) {
    centered(ui, center, icon.encode_utf8(&mut [0; 4]), size, weight::REGULAR, color);
}

/// The ring around whatever the keyboard is on.
fn focus_ring(ui: &Ui, response: &Response, rect: Rect, radius: f32, colors: &Colors) {
    if response.has_focus() {
        ui.painter().rect_stroke(rect.expand(1.0), radius + 1.0, Stroke::new(2.0, colors.text), StrokeKind::Outside);
    }
}

fn draw_effect(ui: &Ui, center: Pos2, effect: Effect, color: Color32) {
    const SIZE: f32 = 18.0;
    let glyph = match effect {
        // A disc, as solid as the color is.
        Effect::StaticColor => {
            ui.painter().circle_filled(center, 7.0, color);
            return;
        }
        // Two of the flash's bolts.
        Effect::DoubleFlash => {
            draw_icon(ui, center - vec2(4.5, 0.0), icon::FLASH, 15.0, color);
            draw_icon(ui, center + vec2(4.5, 0.0), icon::FLASH, 15.0, color);
            return;
        }
        Effect::Pulse => icon::PULSE,
        Effect::Flash => icon::FLASH,
        Effect::ColorCycle => icon::COLOR_CYCLE,
        Effect::Scanner => icon::SCANNER,
        Effect::Expand => icon::EXPAND,
        Effect::RainbowWave => icon::WAVE,
        Effect::StarSlide => icon::STAR_SLIDE,
        Effect::Meteor => icon::METEOR,
        Effect::Shaking => icon::SHAKING,
        Effect::Recover => icon::RECOVER,
        Effect::DoubleMeteor => icon::DOUBLE_METEOR,
        Effect::ColorStack => icon::COLOR_STACK,
        Effect::ColorRain => icon::COLOR_RAIN,
        Effect::Off => icon::OFF,
    };
    draw_icon(ui, center, glyph, SIZE, color);
}

/// One effect: its picture over its name, filled when it's the chosen one.
fn tile(ui: &mut Ui, colors: &Colors, effect: Effect, chosen: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(TILE, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), chosen, effect.display_name()));
    if ui.is_rect_visible(rect) {
        let (fill, ink, heft) = match (chosen, response.hovered()) {
            (true, _) => (colors.accent, colors.on_accent, weight::SEMIBOLD),
            (false, true) => (colors.tile_hovered, colors.text, weight::MEDIUM),
            (false, false) => (colors.tile, colors.text, weight::MEDIUM),
        };
        ui.painter().rect_filled(rect, 9.0, fill);
        focus_ring(ui, &response, rect, 9.0, colors);
        draw_effect(ui, pos2(rect.center().x, rect.top() + 19.0), effect, ink);
        centered(ui, pos2(rect.center().x, rect.bottom() - 13.5), short_name(effect), SMALL, heft, ink);
    }
    response.on_hover_text(format!("{}: {}", effect.display_name(), summary(effect)))
}

/// One named color: a disc with its name under it, and a ring around the chosen one.
fn swatch(ui: &mut Ui, colors: &Colors, name: &str, color: Rgb, chosen: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(SWATCH, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), chosen, name));
    if ui.is_rect_visible(rect) {
        let center = pos2(rect.center().x, rect.top() + DISC + 4.0);
        let painter = ui.painter();
        painter.circle_filled(center, DISC, color32(color));
        // A hairline, so white isn't lost on a light window nor a dark color on a dark one.
        painter.circle_stroke(center, DISC - 0.5, Stroke::new(1.0, colors.line));
        if chosen {
            painter.circle_stroke(center, DISC + 3.0, Stroke::new(2.0, colors.text));
        } else if response.hovered() || response.has_focus() {
            painter.circle_stroke(center, DISC + 3.0, Stroke::new(1.5, colors.mark));
        }
        let (ink, heft) = if chosen { (colors.text, weight::SEMIBOLD) } else { (colors.secondary, weight::REGULAR) };
        centered(ui, pos2(rect.center().x, rect.bottom() - 6.5), name, 9.5, heft, ink);
    }
    response.on_hover_text(format!("{name} (#{})", hex(color)))
}

/// A button that is only an icon, with its name for assistive technology and a hover text.
fn icon_button(ui: &mut Ui, colors: &Colors, glyph: char, name: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    if ui.is_rect_visible(rect) {
        if response.hovered() {
            ui.painter().rect_filled(rect, 7.0, if response.is_pointer_button_down_on() { colors.tile_hovered } else { colors.tile });
        }
        focus_ring(ui, &response, rect, 7.0, colors);
        draw_icon(ui, rect.center(), glyph, 16.0, if response.hovered() { colors.text } else { colors.secondary });
    }
    response
}

/// A button that is only its words.
fn text_button(ui: &mut Ui, colors: &Colors, name: &str) -> Response {
    let words = look::line(ui, name, 13.0, weight::MEDIUM, colors.text);
    let (rect, response) = ui.allocate_exact_size(words.size() + vec2(20.0, 10.0), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    if ui.is_rect_visible(rect) {
        let fill = if response.hovered() { colors.tile_hovered } else { colors.tile };
        ui.painter().rect_filled(rect, 7.0, fill);
        focus_ring(ui, &response, rect, 7.0, colors);
        ui.painter().galley(rect.center() - words.size() / 2.0, words, colors.text);
    }
    response
}

/// What is being asked of a slider in this pass.
struct Slide {
    /// Where along the slider the pointer is holding it, 0 to 1.
    held_at: Option<f32>,
    /// Steps up, less steps down, from the arrow keys and from assistive technology.
    steps: i32,
    /// A value assistive technology set outright.
    set: Option<f64>,
}

/// Reads what the pointer, the keyboard and assistive technology ask of the slider that
/// `response` is, whose handle's middle travels from `left` to `right`.
fn slide(ui: &Ui, response: &Response, left: f32, right: f32) -> Slide {
    if !ui.is_enabled() {
        return Slide { held_at: None, steps: 0, set: None };
    }
    let held_at = response.interact_pointer_pos().map(|pointer| ((pointer.x - left) / (right - left)).clamp(0.0, 1.0));
    let mut steps = 0;
    if response.has_focus() {
        // The arrows move the handle, where they'd otherwise move on to the next control.
        ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, EventFilter { horizontal_arrows: true, ..Default::default() }));
        steps += ui.input(|input| input.num_presses(Key::ArrowRight) as i32 - input.num_presses(Key::ArrowLeft) as i32);
    }
    let (asked, set) = ui.input(|input| {
        let count = |action| input.num_accesskit_action_requests(response.id, action) as i32;
        let set = input.accesskit_action_requests(response.id, Action::SetValue).filter_map(|request| match request.data {
            Some(ActionData::NumericValue(value)) => Some(value),
            _ => None,
        });
        (count(Action::Increment) - count(Action::Decrement), set.last())
    });
    Slide { held_at, steps: steps + asked, set }
}

/// Tells assistive technology that `response` is a slider, by what name, and where it stands.
fn describe_slider(ui: &Ui, response: &Response, name: &str, value: f64, lowest: f64, highest: f64) {
    response.widget_info(|| WidgetInfo::slider(ui.is_enabled(), value, name));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_min_numeric_value(lowest);
        node.set_max_numeric_value(highest);
        node.set_numeric_value_step(1.0);
        node.add_action(Action::SetValue);
        node.add_action(Action::Increment);
        node.add_action(Action::Decrement);
    });
}

/// A slider over a few whole numbers, with a mark on its rail for each. Returns its response,
/// marked as changed when `value` was.
fn level(ui: &mut Ui, colors: &Colors, name: &str, value: &mut u8, lowest: u8, highest: u8, width: f32) -> Response {
    const HANDLE: Vec2 = vec2(9.0, 18.0);
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, ROW), Sense::click_and_drag());
    let (left, right) = (rect.left() + HANDLE.x / 2.0, rect.right() - HANDLE.x / 2.0);
    let span = f32::from(highest - lowest);

    let asked = slide(ui, &response, left, right);
    let mut wanted = i32::from(*value) + asked.steps;
    if let Some(held_at) = asked.held_at {
        wanted = i32::from(lowest) + (held_at * span).round() as i32;
    }
    if let Some(set) = asked.set {
        wanted = set.round() as i32;
    }
    let wanted = wanted.clamp(i32::from(lowest), i32::from(highest)) as u8;
    if wanted != *value {
        *value = wanted;
        response.mark_changed();
    }
    describe_slider(ui, &response, name, f64::from(*value), f64::from(lowest), f64::from(highest));

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let middle = rect.center().y;
        painter.rect_filled(Rect::from_x_y_ranges(rect.x_range(), middle - 2.0..=middle + 2.0), 2.0, colors.rail);
        let place = |level: u8| left + (right - left) * f32::from(level - lowest) / span;
        for mark in lowest..=highest {
            painter.rect_filled(Rect::from_center_size(pos2(place(mark), middle), vec2(1.5, 8.0)), 0.75, colors.mark);
        }
        let handle = Rect::from_center_size(pos2(place(*value), middle), HANDLE);
        painter.rect(handle, HANDLE.x / 2.0, colors.handle, Stroke::new(1.0, colors.handle_edge), StrokeKind::Outside);
        focus_ring(ui, &response, handle, HANDLE.x / 2.0, colors);
    }
    response
}

/// The strip of hues: every fully saturated color in a row, and a handle on the chosen one
/// when it is one of them. Returns its response, marked as changed when `color` was.
fn hue_strip(ui: &mut Ui, colors: &Colors, color: &mut Rgb) -> Response {
    /// How far one press of an arrow key goes: 5 degrees of the 360.
    const STEP: f32 = 5.0 / 360.0;
    let (rect, mut response) = ui.allocate_exact_size(vec2(WIDTH, STRIP), Sense::click_and_drag());
    let radius = STRIP / 2.0;
    let (left, right) = (rect.left() + radius, rect.right() - radius);
    let hue = hue_of_color(*color);

    let asked = slide(ui, &response, left, right);
    // The far end is the near end's red again, so stop just short of it.
    let wanted = if let Some(held_at) = asked.held_at {
        Some(held_at.min(0.999))
    } else if let Some(degrees) = asked.set {
        Some((degrees as f32 / 360.0).clamp(0.0, 0.999))
    } else if asked.steps != 0 {
        Some((hue.unwrap_or(0.0) + asked.steps as f32 * STEP).rem_euclid(1.0))
    } else {
        None
    };
    if let Some(wanted) = wanted.map(color_of_hue).filter(|wanted| wanted != color) {
        *color = wanted;
        response.mark_changed();
    }
    let hue = hue_of_color(*color);
    describe_slider(ui, &response, "Hue", f64::from(hue.unwrap_or(0.0) * 360.0).round(), 0.0, 359.0);

    if ui.is_rect_visible(rect) {
        ui.painter().add(Shape::mesh(rainbow(rect, ui.ctx().pixels_per_point())));
        if let Some(hue) = hue {
            let center = pos2(left + hue * (right - left), rect.center().y);
            let painter = ui.painter();
            painter.circle_filled(center, radius, Color32::from_black_alpha(70));
            painter.circle_filled(center, radius - 1.0, Color32::WHITE);
            painter.circle_filled(center, radius - 3.0, color32(*color));
        }
        focus_ring(ui, &response, rect, radius, colors);
    }
    response
}

/// The strip of hues as triangles: a bar with round ends, red at both ends and every hue in
/// between, its edge softened over one pixel as egui softens the shapes it makes itself.
fn rainbow(rect: Rect, pixels_per_point: f32) -> Mesh {
    /// Slices to an end's quarter turn, and to the straight run between the ends.
    const END: usize = 8;
    const RUN: usize = 72;
    let radius = rect.height() / 2.0;
    let (left, right, middle) = (rect.left() + radius, rect.right() - radius, rect.center().y);
    let soft = 0.5 / pixels_per_point;

    // Each slice: where it crosses the strip, and which way the edge faces there.
    let mut slices: Vec<(f32, Vec2)> = Vec::with_capacity(2 * END + RUN + 1);
    let quarter = std::f32::consts::FRAC_PI_2;
    slices.extend((0..END).map(|step| {
        let turn = quarter * step as f32 / END as f32;
        (left - radius * turn.cos(), vec2(-turn.cos(), turn.sin()))
    }));
    slices.extend((0..=RUN).map(|step| (left + (right - left) * step as f32 / RUN as f32, vec2(0.0, 1.0))));
    slices.extend((1..=END).map(|step| {
        let turn = quarter * step as f32 / END as f32;
        (right + radius * turn.sin(), vec2(turn.sin(), turn.cos()))
    }));

    let mut mesh = Mesh::default();
    for (index, &(x, facing)) in slices.iter().enumerate() {
        let color = color32(color_of_hue(((x - left) / (right - left)).clamp(0.0, 0.999)));
        let (top, bottom) = (pos2(x, middle - radius * facing.y), pos2(x, middle + radius * facing.y));
        let (up, down) = (vec2(facing.x, -facing.y) * soft, vec2(facing.x, facing.y) * soft);
        // Four points down each slice: just outside the top edge, just inside it, and the
        // same at the bottom.
        mesh.colored_vertex(top + up, Color32::TRANSPARENT);
        mesh.colored_vertex(top - up, color);
        mesh.colored_vertex(bottom - down, color);
        mesh.colored_vertex(bottom + down, Color32::TRANSPARENT);
        if index > 0 {
            let (before, here) = ((index as u32 - 1) * 4, index as u32 * 4);
            for band in 0..3 {
                mesh.add_triangle(before + band, here + band, before + band + 1);
                mesh.add_triangle(here + band, here + band + 1, before + band + 1);
            }
        }
    }
    mesh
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
        look::apply(ui.ctx());
        let colors = look::colors_of(ui);
        let shown = Frame::new().fill(colors.background).inner_margin(MARGIN).show(ui, |ui| self.contents(ui, &colors));
        (shown.inner, shown.response.rect.size())
    }

    fn contents(&mut self, ui: &mut Ui, colors: &Colors) -> Option<Request> {
        let before = self.settings;
        let mut request = None;
        // Every gap is put in by hand.
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.set_width(WIDTH);

        if self.header(ui, colors) {
            request = Some(Request::SendAgain);
        }
        divider(ui, colors);

        let effect = self.settings.effect;
        for effects in Effect::ALL.chunks(4) {
            let mut tiles = row(ui, TILE.y);
            for (index, &each) in effects.iter().enumerate() {
                if index > 0 {
                    tiles.add_space(GAP);
                }
                if tile(&mut tiles, colors, each, each == effect).clicked() {
                    self.settings.effect = each;
                }
            }
            ui.add_space(GAP);
        }
        ui.add_space(2.0);
        boxed(ui, vec2(WIDTH, NOTICE_LINES * LINE), Layout::top_down(Align::Min))
            .add(Label::new(text(summary(self.settings.effect), SMALL, weight::REGULAR, colors.secondary).line_height(Some(LINE))).wrap());
        ui.add_space(10.0);

        let effect = self.settings.effect;
        ui.add_enabled_ui(effect.uses_color(), |ui| self.color(ui, colors));
        ui.add_space(14.0);

        for (name, value, used, lowest, highest, low, high) in [
            (
                "Speed",
                &mut self.settings.speed,
                effect.uses_speed(),
                LightingSettings::SPEED_MIN,
                LightingSettings::SPEED_MAX,
                icon::SLOW,
                icon::FAST,
            ),
            (
                "Brightness",
                &mut self.settings.brightness,
                effect.uses_brightness(),
                LightingSettings::BRIGHTNESS_MIN,
                LightingSettings::BRIGHTNESS_MAX,
                icon::DIM,
                icon::BRIGHT,
            ),
        ] {
            ui.add_enabled_ui(used, |ui| {
                const NAME: f32 = 78.0;
                const END: f32 = 26.0;
                let mut levels = row(ui, ROW);
                let (name_at, _) = levels.allocate_exact_size(vec2(NAME, ROW), Sense::hover());
                let words = look::line(&levels, name, 13.0, weight::REGULAR, colors.text);
                levels.painter().galley(pos2(name_at.left(), name_at.center().y - words.size().y / 2.0), words, colors.text);
                let (low_at, _) = levels.allocate_exact_size(vec2(END, ROW), Sense::hover());
                draw_icon(&levels, low_at.center() - vec2(3.0, 0.0), low, 15.0, colors.secondary);
                let slider = level(&mut levels, colors, name, value, lowest, highest, WIDTH - NAME - 2.0 * END);
                let (high_at, _) = levels.allocate_exact_size(vec2(END, ROW), Sense::hover());
                draw_icon(&levels, high_at.center() + vec2(3.0, 0.0), high, 15.0, colors.secondary);
                slider.on_hover_text(match name {
                    "Speed" => format!("Speed {value} of {highest}"),
                    _ => format!("Brightness {}%", BRIGHTNESS_PERCENT[usize::from(*value).clamp(1, BRIGHTNESS_PERCENT.len()) - 1]),
                });
            });
            ui.add_space(6.0);
        }
        divider(ui, colors);

        let mut footer = row(ui, 28.0);
        footer.add(
            Label::new(text(concat!("Glowbar ", env!("CARGO_PKG_VERSION")), SMALL, weight::REGULAR, colors.secondary)).selectable(false),
        );
        footer.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let quit = text_button(ui, colors, "Quit Glowbar");
            if quit.on_hover_text("Close this window and stop Glowbar in the background too (Ctrl+Q)").clicked() {
                request = Some(Request::Quit);
            }
        });

        if request.is_none() && self.settings != before {
            request = Some(Request::Changed);
        }
        request
    }

    /// The status: a dot, whether a monitor is connected, what stands in the way if anything
    /// does, and a button to send the settings again. Returns whether that was clicked.
    fn header(&mut self, ui: &mut Ui, colors: &Colors) -> bool {
        const TITLE: f32 = 20.0;
        const DOT: f32 = 20.0;
        const BUTTON: f32 = 28.0;
        let notice = NOTICE_LINES * LINE;
        let mut header = boxed(ui, vec2(WIDTH, TITLE + notice), Layout::left_to_right(Align::Min));
        header.spacing_mut().item_spacing = Vec2::ZERO;

        // A dot beside the words: filled when a monitor is connected, hollow when not.
        let (dot, _) = header.allocate_exact_size(vec2(DOT, TITLE), Sense::hover());
        let center = pos2(dot.left() + 5.0, dot.center().y);
        if self.monitor_connected {
            header.painter().circle_filled(center, 4.5, colors.connected);
        } else {
            header.painter().circle_stroke(center, 4.0, Stroke::new(1.5, colors.secondary));
        }

        let mut words = boxed(&mut header, vec2(WIDTH - DOT - BUTTON, TITLE + notice), Layout::top_down(Align::Min));
        words.spacing_mut().item_spacing = Vec2::ZERO;
        let title = if self.monitor_connected { "Monitor connected" } else { "No monitor connected" };
        boxed(&mut words, vec2(WIDTH - DOT - BUTTON, TITLE), Layout::left_to_right(Align::Center))
            .add(Label::new(text(title, 14.0, weight::SEMIBOLD, colors.text)).selectable(false));
        // A problem takes the hint's place, in room that's there either way. One too long
        // for the room scrolls in it.
        ScrollArea::vertical().max_height(notice).min_scrolled_height(notice).auto_shrink(false).show(&mut words, |ui| {
            ui.set_width(ui.available_width() - 8.0);
            match &self.problem {
                // Brighter than the hint, so it isn't taken for one.
                Some(problem) => ui.add(Label::new(text(problem, SMALL, weight::MEDIUM, colors.text).line_height(Some(LINE))).wrap()),
                None => ui.add(Label::new(text(HINT, SMALL, weight::REGULAR, colors.secondary).line_height(Some(LINE))).wrap()),
            }
        });

        icon_button(&mut header, colors, icon::SEND_AGAIN, "Send Again").on_hover_text("Send these settings to the monitor again").clicked()
    }

    /// The color: the named ones, the strip of hues, and a field for any other.
    fn color(&mut self, ui: &mut Ui, colors: &Colors) {
        let mut swatches = row(ui, SWATCH.y);
        for (name, color) in COLOR_PRESETS {
            if swatch(&mut swatches, colors, name, color, self.settings.color == color).clicked() {
                self.settings.color = color;
            }
        }
        ui.add_space(8.0);
        hue_strip(ui, colors, &mut self.settings.color);
        ui.add_space(10.0);

        let mut any = row(ui, ROW);
        any.spacing_mut().interact_size = vec2(ROW, ROW);
        let Rgb { red, green, blue } = self.settings.color;
        let mut picked = [red, green, blue];
        let well = any.color_edit_button_srgb(&mut picked);
        any.ctx().accesskit_node_builder(well.id, |node| node.set_label("Any color"));
        if well.on_hover_text("Pick any color").changed() {
            self.settings.color = Rgb { red: picked[0], green: picked[1], blue: picked[2] };
        }
        let (hash, _) = any.allocate_exact_size(vec2(26.0, ROW), Sense::hover());
        any.painter().text(hash.center(), Align2::CENTER_CENTER, "#", TextStyle::Body.resolve(any.style()), colors.secondary);
        let field = any.add(
            TextEdit::singleline(&mut self.hex)
                .font(TextStyle::Monospace)
                .desired_width(60.0)
                .min_size(vec2(0.0, ROW))
                .margin(Margin::symmetric(8, 0))
                .align(Align2::LEFT_CENTER)
                .char_limit(7),
        );
        any.ctx().accesskit_node_builder(field.id, |node| node.set_label("Hex"));
        if field.changed() {
            // Applied as soon as it reads as a color; half-typed text changes nothing.
            if let Some(color) = Rgb::from_hex(&self.hex) {
                self.settings.color = color;
            }
        } else if !field.has_focus() {
            self.hex = hex(self.settings.color);
        }
    }
}
