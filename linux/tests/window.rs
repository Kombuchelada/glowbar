//! The application window's contents, clicked and typed in through the accessibility tree,
//! with no window or display: what each control changes and which ones an effect leaves off.
#![cfg(feature = "window")]

use egui::accesskit::Role;
use egui::{Context, RawInput, Vec2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use glowbar::protocol::{Effect, LightingSettings, Rgb};
use glowbar::window::{self, Panel, Request};

const STATIC: LightingSettings = LightingSettings { effect: Effect::StaticColor, color: Rgb::ORANGE, speed: 3, brightness: 10 };

/// The panel and everything it has asked for so far.
struct Window {
    panel: Panel,
    requests: Vec<Request>,
}

fn window(settings: LightingSettings) -> Harness<'static, Window> {
    let mut harness = Harness::new_ui_state(
        |ui, window: &mut Window| window.requests.extend(window.panel.ui(ui)),
        Window { panel: Panel::new(settings), requests: Vec::new() },
    );
    harness.run();
    harness
}

fn is_disabled(harness: &Harness<'_, Window>, label: &str) -> bool {
    harness.get_by_label(label).accesskit_node().is_disabled()
}

fn slider_is_disabled(harness: &Harness<'_, Window>, label: &str) -> bool {
    harness.get_by_role_and_label(Role::Slider, label).accesskit_node().is_disabled()
}

#[test]
fn choosing_an_effect_changes_the_effect_and_nothing_else() {
    let mut harness = window(STATIC);
    harness.get_by_label("Double Meteor").click();
    harness.run();

    assert_eq!(harness.state().panel.settings, LightingSettings { effect: Effect::DoubleMeteor, ..STATIC });
    assert_eq!(harness.state().requests, [Request::Changed]);

    // Every effect has a button, Off among them.
    harness.get_by_label("Off").click();
    harness.run();
    assert_eq!(harness.state().panel.settings.effect, Effect::Off);
    for effect in Effect::ALL {
        harness.get_by_label(effect.display_name());
    }
}

#[test]
fn choosing_a_named_color_changes_the_color() {
    let mut harness = window(STATIC);
    harness.get_by_label("Blue").click();
    harness.run();

    assert_eq!(harness.state().panel.settings, LightingSettings { color: Rgb { red: 0, green: 80, blue: 255 }, ..STATIC });
    assert_eq!(harness.state().requests, [Request::Changed]);
}

#[test]
fn a_color_typed_as_hex_applies_once_it_reads_as_a_color() {
    let mut harness = window(STATIC);
    let field = harness.get_by_label("Hex");
    field.focus();
    harness.run();
    harness.get_by_label("Hex").set_text_value_accesskit("12AB");
    harness.run();
    assert_eq!(harness.state().panel.settings, STATIC, "half a color changes nothing");

    harness.get_by_label("Hex").set_text_value_accesskit("12ABEF");
    harness.run();
    assert_eq!(harness.state().panel.settings.color, Rgb { red: 0x12, green: 0xAB, blue: 0xEF });
}

#[test]
fn the_settings_an_effect_ignores_are_switched_off() {
    // Static has a color and a brightness but no speed.
    let harness = window(STATIC);
    assert!(!is_disabled(&harness, "Blue") && !is_disabled(&harness, "Hex") && !slider_is_disabled(&harness, "Hue"));
    assert!(slider_is_disabled(&harness, "Speed") && !slider_is_disabled(&harness, "Brightness"));

    // Pulse has a color and a speed but no brightness.
    let harness = window(LightingSettings { effect: Effect::Pulse, ..STATIC });
    assert!(!is_disabled(&harness, "Blue"));
    assert!(!slider_is_disabled(&harness, "Speed") && slider_is_disabled(&harness, "Brightness"));

    // Wave has its own colors.
    let harness = window(LightingSettings { effect: Effect::RainbowWave, ..STATIC });
    assert!(is_disabled(&harness, "Blue") && is_disabled(&harness, "Hex") && slider_is_disabled(&harness, "Hue"));

    // Off has nothing to set, but the effects stay available to turn it back on.
    let harness = window(LightingSettings { effect: Effect::Off, ..STATIC });
    assert!(is_disabled(&harness, "Blue") && slider_is_disabled(&harness, "Speed") && slider_is_disabled(&harness, "Brightness"));
    assert!(!is_disabled(&harness, "Static"));
}

#[test]
fn the_sliders_set_speed_and_brightness() {
    let mut harness = window(LightingSettings { effect: Effect::Meteor, ..STATIC });
    harness.get_by_role_and_label(Role::Slider, "Speed").set_value_accesskit(6.0);
    harness.run();
    assert_eq!(harness.state().panel.settings.speed, 6);

    harness.get_by_role_and_label(Role::Slider, "Brightness").set_value_accesskit(4.0);
    harness.run();
    assert_eq!(harness.state().panel.settings, LightingSettings { effect: Effect::Meteor, speed: 6, brightness: 4, ..STATIC });
}

#[test]
fn the_strip_of_hues_sets_a_fully_saturated_color() {
    // Hues are told to assistive technology in degrees around the color wheel.
    let mut harness = window(STATIC);
    harness.get_by_role_and_label(Role::Slider, "Hue").set_value_accesskit(120.0);
    harness.run();
    assert_eq!(harness.state().panel.settings, LightingSettings { color: Rgb { red: 0, green: 255, blue: 0 }, ..STATIC });
    assert_eq!(harness.state().requests, [Request::Changed]);

    harness.get_by_role_and_label(Role::Slider, "Hue").set_value_accesskit(240.0);
    harness.run();
    assert_eq!(harness.state().panel.settings.color, Rgb { red: 0, green: 0, blue: 255 });
}

#[test]
fn a_slider_goes_where_the_pointer_holds_it() {
    let mut harness = window(LightingSettings { effect: Effect::Meteor, ..STATIC });
    // Three quarters of the way along Speed's six marks, the nearest is the fifth.
    let speed = harness.get_by_role_and_label(Role::Slider, "Speed").rect();
    let held = speed.left_center() + vec2(speed.width() * 0.75, 0.0);
    harness.drag_at(held);
    harness.run();
    harness.drop_at(held);
    harness.run();
    assert_eq!(harness.state().panel.settings, LightingSettings { effect: Effect::Meteor, speed: 5, ..STATIC });

    // The strip's handle is as wide as the strip is high, and its middle travels from half
    // of that inside one end to half inside the other. A third of the way along is green.
    let hue = harness.get_by_role_and_label(Role::Slider, "Hue").rect();
    let third = pos2(hue.left() + hue.height() / 2.0 + (hue.width() - hue.height()) / 3.0, hue.center().y);
    harness.drag_at(third);
    harness.run();
    harness.drop_at(third);
    harness.run();
    let Rgb { red, green, blue } = harness.state().panel.settings.color;
    assert!(red <= 2 && green == 255 && blue <= 2, "{red} {green} {blue} is not green");
}

#[test]
fn send_again_and_quit_ask_for_just_that() {
    let mut harness = window(STATIC);
    harness.get_by_label("Send Again").click();
    harness.run();
    harness.get_by_label("Quit Glowbar").click();
    harness.run();

    assert_eq!(harness.state().requests, [Request::SendAgain, Request::Quit]);
    assert_eq!(harness.state().panel.settings, STATIC);
}

#[test]
fn the_first_lines_say_what_stands_between_the_settings_and_the_bar() {
    const HINT: &str = "Closing this window leaves Glowbar running in the background.";
    let mut harness = window(STATIC);
    harness.get_by_label("No monitor connected");
    harness.get_by_label(HINT);

    harness.state_mut().panel.monitor_connected = true;
    harness.state_mut().panel.problem = Some("No permission to open /dev/hidraw3.".to_owned());
    harness.run();
    harness.get_by_label("Monitor connected");
    assert!(harness.query_by_label("No monitor connected").is_none());
    harness.get_by_label("No permission to open /dev/hidraw3.");
    assert!(harness.query_by_label(HINT).is_none(), "a problem takes the hint's place");

    harness.state_mut().panel.problem = None;
    harness.run();
    assert!(harness.query_by_label_contains("No permission").is_none());
    harness.get_by_label(HINT);
}

/// How much room the panel takes once laid out.
fn laid_out(panel: &mut Panel) -> Vec2 {
    let context = Context::default();
    let mut size = Vec2::ZERO;
    for _ in 0..3 {
        let mut output = context.run_ui(RawInput::default(), |ui| {
            panel.ui(ui);
            size = ui.min_rect().size();
        });
        output.textures_delta.clear();
    }
    size
}

#[test]
fn the_window_is_made_to_fit_the_panel_whatever_the_panel_shows() {
    // The window gets this size once, before it opens, and keeps it.
    let fitted = window::size();
    assert!(fitted.x > 300.0 && fitted.y > 300.0, "{fitted:?} is no size for a window");

    assert_eq!(laid_out(&mut Panel::new(STATIC)), fitted);
    assert_eq!(laid_out(&mut Panel::new(LightingSettings { effect: Effect::Off, ..STATIC })), fitted);

    // A problem is spelled out in room that is there anyway, however long it runs.
    let mut panel = Panel::new(STATIC);
    panel.problem = Some("No permission to open /dev/hidraw3.".to_owned());
    assert_eq!(laid_out(&mut panel), fitted);
    panel.problem = Some("Could not save the settings to /home/someone/.config/glowbar/settings.conf: Permission denied. ".repeat(4));
    assert_eq!(laid_out(&mut panel), fitted);
}
