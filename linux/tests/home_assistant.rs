//! What Home Assistant hears from Glowbar and what its commands do: the same topics and
//! payloads as the Mac app (docs/HOME_ASSISTANT.md). Also the file that says where the
//! broker is, and the device ID that has to outlive restarts.
#![cfg(feature = "home-assistant")]

use std::fs;
use std::path::PathBuf;

use glowbar::home_assistant::{Broker, Device, Incoming, Message, saved_id};
use glowbar::protocol::{Effect, LightingSettings, Rgb};
use serde_json::{Value, json};

fn device() -> Device {
    Device {
        id: "abc123".to_owned(),
        name: "Glowbar on Test Box".to_owned(),
        discovery_prefix: "homeassistant".to_owned(),
        software_version: Some("1.1.0".to_owned()),
    }
}

fn json_of(message: &Message) -> Value {
    serde_json::from_str(&message.payload).expect("a JSON payload")
}

fn retained(topic: &str, payload: &str) -> Message {
    Message { topic: topic.to_owned(), payload: payload.to_owned(), retain: true }
}

const STATIC: LightingSettings = LightingSettings { effect: Effect::StaticColor, color: Rgb::ORANGE, speed: 3, brightness: 10 };

/// What a command on the light's command topic leaves of `current`.
fn after(command: &str, current: LightingSettings, last_lit_effect: Effect) -> Incoming {
    device().incoming("glowbar/abc123/set", command.as_bytes(), &current, last_lit_effect)
}

#[test]
fn discovery_describes_the_light() {
    let [light, _] = device().discovery_messages();
    assert_eq!(light.topic, "homeassistant/light/glowbar_abc123/light/config");
    assert!(light.retain);
    let config = json_of(&light);
    assert_eq!(config["schema"], "json");
    // Null, not absent: the entity takes the device's name.
    assert_eq!(config.get("name"), Some(&Value::Null));
    assert_eq!(config["unique_id"], "glowbar_abc123_light");
    assert_eq!(config["command_topic"], "glowbar/abc123/set");
    assert_eq!(config["state_topic"], "glowbar/abc123/state");
    assert_eq!(config["brightness"], true);
    assert_eq!(config["brightness_scale"], 10);
    assert_eq!(config["supported_color_modes"], json!(["rgb"]));
    assert_eq!(config["effect"], true);
    let effects = config["effect_list"].as_array().expect("an effect list");
    assert_eq!(effects.len(), 15);
    assert!(effects.contains(&json!("Double Meteor")) && !effects.contains(&json!("Off")));
    assert_eq!(config["availability_mode"], "all");
    assert_eq!(config["availability"], json!([{ "topic": "glowbar/abc123/status" }, { "topic": "glowbar/abc123/monitor" }]));
    assert_eq!(config["device"]["identifiers"], json!(["glowbar_abc123"]));
    assert_eq!(config["device"]["name"], "Glowbar on Test Box");
    assert_eq!(config["device"]["sw_version"], "1.1.0");
}

#[test]
fn discovery_describes_the_speed_as_a_number_of_the_same_device() {
    let [light, speed] = device().discovery_messages();
    assert_eq!(speed.topic, "homeassistant/number/glowbar_abc123/speed/config");
    assert!(speed.retain);
    let config = json_of(&speed);
    assert_eq!(config["unique_id"], "glowbar_abc123_speed");
    assert_eq!(config["command_topic"], "glowbar/abc123/speed/set");
    assert_eq!(config["state_topic"], "glowbar/abc123/state");
    assert_eq!(config["value_template"], "{{ value_json.speed }}");
    assert_eq!((&config["min"], &config["max"], &config["step"]), (&json!(1), &json!(6), &json!(1)));
    assert_eq!(config["availability"], json_of(&light)["availability"]);
    assert_eq!(config["device"], json_of(&light)["device"]);
}

#[test]
fn a_custom_discovery_prefix_moves_discovery_and_the_status_it_listens_for() {
    let custom = Device { discovery_prefix: "ha".to_owned(), ..device() };
    assert!(custom.discovery_messages().iter().all(|message| message.topic.starts_with("ha/")));
    assert_eq!(custom.command_topics(), ["glowbar/abc123/set", "glowbar/abc123/speed/set", "ha/status"]);
}

#[test]
fn availability_and_the_will_are_retained() {
    assert_eq!(device().will(), retained("glowbar/abc123/status", "offline"));
    assert_eq!(device().availability(true), retained("glowbar/abc123/status", "online"));
    assert_eq!(device().monitor_availability(true), retained("glowbar/abc123/monitor", "online"));
    assert_eq!(device().monitor_availability(false), retained("glowbar/abc123/monitor", "offline"));
}

#[test]
fn the_state_says_what_is_showing() {
    let pulse = LightingSettings { effect: Effect::Pulse, color: Rgb { red: 1, green: 2, blue: 3 }, speed: 4, brightness: 7 };
    let on = device().state_message(&pulse);
    assert_eq!((on.topic.as_str(), on.retain), ("glowbar/abc123/state", true));
    assert_eq!(
        json_of(&on),
        json!({ "state": "ON", "effect": "Pulse", "brightness": 7, "speed": 4, "color_mode": "rgb", "color": { "r": 1, "g": 2, "b": 3 } })
    );

    // Off has no effect, brightness or color to show, but the speed number still has a value.
    let off = device().state_message(&LightingSettings { effect: Effect::Off, speed: 2, ..pulse });
    assert_eq!(json_of(&off), json!({ "state": "OFF", "speed": 2 }));
}

#[test]
fn the_announcement_creates_the_entities_before_saying_anything_about_them() {
    let device = device();
    let [light, speed] = device.discovery_messages();
    assert_eq!(
        device.announcement(&STATIC, false),
        [light, speed, device.availability(true), device.monitor_availability(false), device.state_message(&STATIC)]
    );
}

#[test]
fn turning_off_and_back_on_brings_back_the_last_effect() {
    let meteor = LightingSettings { effect: Effect::Meteor, speed: 5, ..STATIC };
    let off = LightingSettings { effect: Effect::Off, ..meteor };
    assert_eq!(after(r#"{"state":"OFF"}"#, meteor, Effect::Meteor), Incoming::Command(off));
    assert_eq!(after(r#"{"state":"ON"}"#, off, Effect::Meteor), Incoming::Command(meteor));
    // Nothing was ever lit: Static.
    assert_eq!(after(r#"{"state":"ON"}"#, off, Effect::Off), Incoming::Command(LightingSettings { effect: Effect::StaticColor, ..off }));
    // Already on: turning on changes nothing.
    assert_eq!(after(r#"{"state":"ON"}"#, meteor, Effect::Pulse), Incoming::Command(meteor));
}

#[test]
fn a_command_sets_the_effect_brightness_and_color() {
    let command = r#"{"state":"ON","effect":"Double Flash","brightness":3,"color":{"r":10,"g":20,"b":30}}"#;
    let expected = LightingSettings { effect: Effect::DoubleFlash, color: Rgb { red: 10, green: 20, blue: 30 }, brightness: 3, ..STATIC };
    assert_eq!(after(command, STATIC, Effect::StaticColor), Incoming::Command(expected));
    // The command line's name for an effect works as well as the one in the list.
    assert_eq!(
        after(r#"{"state":"ON","effect":"doubleFlash"}"#, STATIC, Effect::StaticColor),
        Incoming::Command(LightingSettings { effect: Effect::DoubleFlash, ..STATIC })
    );
}

#[test]
fn a_color_for_an_effect_that_ignores_color_switches_to_static() {
    let blue = Rgb { red: 0, green: 0, blue: 255 };
    let wave = LightingSettings { effect: Effect::RainbowWave, ..STATIC };
    let command = r#"{"state":"ON","color":{"r":0,"g":0,"b":255}}"#;
    assert_eq!(after(command, wave, Effect::RainbowWave), Incoming::Command(LightingSettings { color: blue, ..STATIC }));
    // Asked for by name in the same command, the effect stays.
    let command = r#"{"state":"ON","effect":"Wave","color":{"r":0,"g":0,"b":255}}"#;
    assert_eq!(after(command, STATIC, Effect::StaticColor), Incoming::Command(LightingSettings { color: blue, ..wave }));
}

#[test]
fn values_out_of_range_are_brought_into_it() {
    let command = r#"{"state":"ON","brightness":0,"color":{"r":300,"g":-4,"b":12.6}}"#;
    let expected = LightingSettings { brightness: 1, color: Rgb { red: 255, green: 0, blue: 13 }, ..STATIC };
    assert_eq!(after(command, STATIC, Effect::StaticColor), Incoming::Command(expected));
    assert_eq!(
        after(r#"{"state":"ON","brightness":99}"#, STATIC, Effect::StaticColor),
        Incoming::Command(LightingSettings { brightness: 10, ..STATIC })
    );
}

#[test]
fn the_speed_topic_takes_a_number() {
    let speed = |payload: &str| device().incoming("glowbar/abc123/speed/set", payload.as_bytes(), &STATIC, Effect::StaticColor);
    assert_eq!(speed("4.0"), Incoming::Command(LightingSettings { speed: 4, ..STATIC }));
    assert_eq!(speed(" 2 "), Incoming::Command(LightingSettings { speed: 2, ..STATIC }));
    assert_eq!(speed("9"), Incoming::Command(LightingSettings { speed: 6, ..STATIC }));
    assert_eq!(speed("0"), Incoming::Command(LightingSettings { speed: 1, ..STATIC }));
    for not_a_speed in ["fast", "", "nan", "inf"] {
        assert_eq!(speed(not_a_speed), Incoming::Ignored, "{not_a_speed:?}");
    }
}

#[test]
fn what_it_cannot_use_changes_nothing() {
    assert_eq!(after("not json", STATIC, Effect::StaticColor), Incoming::Ignored);
    assert_eq!(after("[1, 2]", STATIC, Effect::StaticColor), Incoming::Ignored);
    assert_eq!(device().incoming("glowbar/other/set", br#"{"state":"OFF"}"#, &STATIC, Effect::StaticColor), Incoming::Ignored);
    // An effect it doesn't know, a brightness that isn't a number and half a color are each
    // skipped; the rest of the command still counts.
    let flash = LightingSettings { effect: Effect::Flash, ..STATIC };
    let command = r#"{"state":"ON","effect":"Disco","brightness":"high","color":{"r":1,"g":2}}"#;
    assert_eq!(after(command, flash, Effect::Flash), Incoming::Command(flash));
}

#[test]
fn home_assistant_starting_asks_for_the_announcement_again() {
    let status = |payload: &[u8]| device().incoming("homeassistant/status", payload, &STATIC, Effect::StaticColor);
    assert_eq!(status(b"online"), Incoming::HomeAssistantStarted);
    assert_eq!(status(b"offline"), Incoming::Ignored);
}

#[test]
fn reads_the_file_that_says_where_the_broker_is() {
    let text = "\
# Mosquitto on the Home Assistant box
host = homeassistant.local
port = 8884
tls = yes
username = glowbar
password = p@ss = word #1
discovery_prefix = /ha/
";
    let expected = Broker {
        host: "homeassistant.local".to_owned(),
        port: 8884,
        tls: true,
        username: "glowbar".to_owned(),
        // Everything after the first `=`, with only the spaces around it removed.
        password: "p@ss = word #1".to_owned(),
        discovery_prefix: "ha".to_owned(),
    };
    assert_eq!(Broker::parse(text), Ok(Some(expected)));
}

#[test]
fn a_host_is_all_the_file_needs() {
    let plain = Broker::parse("host = 192.168.1.5\n").expect("valid").expect("a broker");
    assert_eq!((plain.port, plain.tls, plain.username.as_str(), plain.discovery_prefix.as_str()), (1883, false, "", "homeassistant"));
    // TLS has its own usual port.
    assert_eq!(Broker::parse("host = broker.example\ntls = yes\n").expect("valid").expect("a broker").port, 8883);
    // No host: Home Assistant isn't set up, which is not an error.
    assert_eq!(Broker::parse("# host = 192.168.1.5\nport = 1883\n"), Ok(None));
    assert_eq!(Broker::parse(""), Ok(None));
}

#[test]
fn a_line_it_cannot_use_is_an_error_that_names_the_line() {
    for bad_line in ["port = 0", "port = 70000", "port = mqtt", "tls = maybe", "user = glowbar", "host homeassistant.local"] {
        let text = format!("# comment\nhost = broker\n{bad_line}\n");
        let problem = Broker::parse(&text).expect_err(bad_line);
        assert!(problem.starts_with("line 3:"), "{bad_line:?} gave {problem:?}");
    }
}

#[test]
fn the_device_id_is_made_once_and_kept() {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("home-assistant-id");
    let _ = fs::remove_dir_all(&directory);
    // The directory doesn't exist yet, as on a first run.
    let path = directory.join("glowbar").join("home-assistant-id");

    let id = saved_id(&path).expect("a new ID");
    assert!(id.len() == 8 && id.bytes().all(|byte| byte.is_ascii_hexdigit()), "{id:?}");
    assert_eq!(saved_id(&path).expect("the saved ID"), id);

    // An ID chosen by hand is kept too.
    fs::write(&path, "desk\n").expect("write");
    assert_eq!(saved_id(&path).expect("the chosen ID"), "desk");

    // One that would break the topics it becomes part of is replaced.
    fs::write(&path, "glowbar/#\n").expect("write");
    let replacement = saved_id(&path).expect("a replacement");
    assert!(replacement.bytes().all(|byte| byte.is_ascii_hexdigit()), "{replacement:?}");
    assert_eq!(saved_id(&path).expect("the saved replacement"), replacement);
}
