//! The light bar as a Home Assistant device, found through MQTT discovery: a light (JSON
//! schema) plus a number for the speed. This is the Linux port of the Mac app's
//! `HomeAssistant.swift`, with the same topics and payloads; see `docs/HOME_ASSISTANT.md`.
//!
//! Availability uses two retained topics and `availability_mode: all`, so the light shows as
//! unavailable when either this computer is gone (asleep, off the network, Glowbar stopped)
//! or the monitor's lighting can't be reached.
//!
//! [`Device`] is pure: it builds the messages and reads the commands. [`Broker`] is the
//! connection's settings file, and [`saved_id`] keeps the device's identity.

use std::fs;
use std::io::{self, Read};
use std::path::Path;

use serde_json::{Value, json};

use crate::protocol::{Effect, LightingSettings, Rgb};

pub const ONLINE: &str = "online";
pub const OFFLINE: &str = "offline";

/// One MQTT message, to publish or as received.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub topic: String,
    pub payload: String,
    pub retain: bool,
}

impl Message {
    fn retained(topic: String, payload: impl Into<String>) -> Message {
        Message { topic, payload: payload.into(), retain: true }
    }
}

/// What a received message asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Incoming {
    /// Home Assistant just started and has forgotten everything that isn't retained:
    /// publish the [`Device::announcement`] again.
    HomeAssistantStarted,
    /// A command, as the settings it leaves.
    Command(LightingSettings),
    /// Not for this device, or not something it understands.
    Ignored,
}

/// One computer's light bar as a Home Assistant device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// Stable for this computer; part of every topic and unique ID.
    pub id: String,
    /// The device's name in Home Assistant, "Glowbar on <computer>".
    pub name: String,
    pub discovery_prefix: String,
    pub software_version: Option<String>,
}

impl Device {
    fn topic(&self, rest: &str) -> String {
        format!("glowbar/{}/{rest}", self.id)
    }

    pub fn state_topic(&self) -> String {
        self.topic("state")
    }

    pub fn command_topic(&self) -> String {
        self.topic("set")
    }

    pub fn speed_command_topic(&self) -> String {
        self.topic("speed/set")
    }

    /// Whether Glowbar on this computer is connected to the broker.
    pub fn status_topic(&self) -> String {
        self.topic("status")
    }

    /// Whether the monitor's lighting controller can be reached from this computer.
    pub fn monitor_topic(&self) -> String {
        self.topic("monitor")
    }

    /// Home Assistant publishes "online" here when it starts.
    pub fn home_assistant_status_topic(&self) -> String {
        format!("{}/status", self.discovery_prefix)
    }

    /// The topics to subscribe to.
    pub fn command_topics(&self) -> [String; 3] {
        [self.command_topic(), self.speed_command_topic(), self.home_assistant_status_topic()]
    }

    /// The effects in Home Assistant's effect list. Off is the light's off state instead.
    pub fn effects() -> impl Iterator<Item = Effect> {
        Effect::ALL.into_iter().filter(|&effect| effect != Effect::Off)
    }

    // Outgoing messages

    /// What the broker publishes for this device if it drops off without saying goodbye.
    pub fn will(&self) -> Message {
        self.availability(false)
    }

    pub fn availability(&self, online: bool) -> Message {
        Message::retained(self.status_topic(), if online { ONLINE } else { OFFLINE })
    }

    pub fn monitor_availability(&self, connected: bool) -> Message {
        Message::retained(self.monitor_topic(), if connected { ONLINE } else { OFFLINE })
    }

    /// The retained messages that make Home Assistant create the light and its speed number.
    pub fn discovery_messages(&self) -> [Message; 2] {
        let light = json!({
            // The entity takes the device's name.
            "name": null,
            "unique_id": format!("glowbar_{}_light", self.id),
            "icon": "mdi:led-strip-variant",
            "schema": "json",
            "state_topic": self.state_topic(),
            "command_topic": self.command_topic(),
            "brightness": true,
            "brightness_scale": LightingSettings::BRIGHTNESS_MAX,
            "supported_color_modes": ["rgb"],
            "effect": true,
            "effect_list": Self::effects().map(Effect::display_name).collect::<Vec<_>>(),
            "flash": false,
            "transition": false,
        });
        let speed = json!({
            "name": "Speed",
            "unique_id": format!("glowbar_{}_speed", self.id),
            "icon": "mdi:speedometer",
            "state_topic": self.state_topic(),
            "value_template": "{{ value_json.speed }}",
            "command_topic": self.speed_command_topic(),
            "min": LightingSettings::SPEED_MIN,
            "max": LightingSettings::SPEED_MAX,
            "step": 1,
            "mode": "slider",
            "entity_category": "config",
        });
        [self.discovery("light", "light", light), self.discovery("number", "speed", speed)]
    }

    fn discovery(&self, component: &str, object: &str, mut config: Value) -> Message {
        let mut device = json!({
            "identifiers": [format!("glowbar_{}", self.id)],
            "name": self.name,
            "manufacturer": "Glowbar",
            "model": "Monitor light bar",
        });
        let mut origin = json!({ "name": "Glowbar", "support_url": "https://github.com/Kombuchelada/glowbar" });
        if let Some(version) = &self.software_version {
            device["sw_version"] = json!(version);
            origin["sw_version"] = json!(version);
        }
        config["availability"] = json!([{ "topic": self.status_topic() }, { "topic": self.monitor_topic() }]);
        config["availability_mode"] = json!("all");
        config["device"] = device;
        config["origin"] = origin;
        Message::retained(format!("{}/{component}/glowbar_{}/{object}/config", self.discovery_prefix, self.id), config.to_string())
    }

    pub fn state_message(&self, settings: &LightingSettings) -> Message {
        let state = if settings.effect == Effect::Off {
            json!({ "state": "OFF", "speed": settings.speed })
        } else {
            let Rgb { red, green, blue } = settings.color;
            json!({
                "state": "ON",
                "speed": settings.speed,
                "effect": settings.effect.display_name(),
                "brightness": settings.brightness,
                "color_mode": "rgb",
                "color": { "r": red, "g": green, "b": blue },
            })
        };
        Message::retained(self.state_topic(), state.to_string())
    }

    /// Everything Home Assistant needs once this device, or Home Assistant itself, has
    /// (re)connected: discovery first, so the entities exist before their availability and
    /// state arrive.
    pub fn announcement(&self, settings: &LightingSettings, monitor_connected: bool) -> Vec<Message> {
        let mut messages = self.discovery_messages().to_vec();
        messages.extend([self.availability(true), self.monitor_availability(monitor_connected), self.state_message(settings)]);
        messages
    }

    // Incoming messages

    /// What a received message asks for, given the settings now.
    ///
    /// Turning on without naming an effect brings back `last_lit_effect`. Picking a color
    /// while the effect ignores color switches to Static, so the color shows on the bar.
    pub fn incoming(&self, topic: &str, payload: &[u8], current: &LightingSettings, last_lit_effect: Effect) -> Incoming {
        if topic == self.home_assistant_status_topic() {
            return if payload == ONLINE.as_bytes() { Incoming::HomeAssistantStarted } else { Incoming::Ignored };
        }
        let mut settings = *current;
        if topic == self.speed_command_topic() {
            let level = std::str::from_utf8(payload).ok().and_then(|text| text.trim().parse::<f64>().ok());
            let Some(speed) = level.and_then(|level| clamped(level, LightingSettings::SPEED_MIN, LightingSettings::SPEED_MAX)) else {
                return Incoming::Ignored;
            };
            settings.speed = speed;
            return Incoming::Command(settings);
        }
        if topic != self.command_topic() {
            return Incoming::Ignored;
        }
        let Ok(Value::Object(command)) = serde_json::from_slice::<Value>(payload) else { return Incoming::Ignored };
        if command.get("state").and_then(Value::as_str).is_some_and(|state| state.eq_ignore_ascii_case("OFF")) {
            settings.effect = Effect::Off;
            return Incoming::Command(settings);
        }
        let requested = command
            .get("effect")
            .and_then(Value::as_str)
            .and_then(|name| Self::effects().find(|effect| effect.display_name() == name || effect.id() == name));
        if let Some(effect) = requested {
            settings.effect = effect;
        } else if settings.effect == Effect::Off {
            settings.effect = if last_lit_effect == Effect::Off { Effect::StaticColor } else { last_lit_effect };
        }
        let level = |value: Option<&Value>, min, max| value.and_then(Value::as_f64).and_then(|level| clamped(level, min, max));
        if let Some(brightness) = level(command.get("brightness"), LightingSettings::BRIGHTNESS_MIN, LightingSettings::BRIGHTNESS_MAX) {
            settings.brightness = brightness;
        }
        if let Some(color) = command.get("color") {
            let channel = |name| level(color.get(name), u8::MIN, u8::MAX);
            if let (Some(red), Some(green), Some(blue)) = (channel("r"), channel("g"), channel("b")) {
                settings.color = Rgb { red, green, blue };
                if requested.is_none() && !settings.effect.uses_color() {
                    settings.effect = Effect::StaticColor;
                }
            }
        }
        Incoming::Command(settings)
    }
}

/// `value` rounded and brought into `min..=max`; nothing for a value that isn't a number.
fn clamped(value: f64, min: u8, max: u8) -> Option<u8> {
    // The cast is exact: the value is a whole number within u8's range by then.
    value.is_finite().then(|| value.round().clamp(f64::from(min), f64::from(max)) as u8)
}

/// How to reach the MQTT broker Home Assistant uses: the contents of `home-assistant.conf`,
/// next to the saved settings.
///
/// ```text
/// host = homeassistant.local
/// port = 1883
/// tls = no
/// username = glowbar
/// password = something secret
/// discovery_prefix = homeassistant
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Broker {
    pub host: String,
    pub port: u16,
    pub tls: bool,
    /// Empty to connect without logging in.
    pub username: String,
    pub password: String,
    pub discovery_prefix: String,
}

impl Broker {
    pub const PORT: u16 = 1883;
    pub const TLS_PORT: u16 = 8883;
    pub const DISCOVERY_PREFIX: &str = "homeassistant";

    /// Reads the text of the file: `key = value` lines, with `#` for comments. Only `host`
    /// is needed, and a file without one means Home Assistant isn't set up. A key it doesn't
    /// know is an error, as is a value it can't use; the error names the line.
    pub fn parse(text: &str) -> Result<Option<Broker>, String> {
        let mut broker = Broker {
            host: String::new(),
            port: 0,
            tls: false,
            username: String::new(),
            password: String::new(),
            discovery_prefix: String::new(),
        };
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let problem = |what: &str| format!("line {}: {what}", index + 1);
            let (key, value) = line.split_once('=').ok_or_else(|| problem("expected `key = value`"))?;
            let value = value.trim();
            match key.trim() {
                "host" => broker.host = value.to_owned(),
                "port" => {
                    broker.port =
                        value.parse().ok().filter(|&port| port != 0).ok_or_else(|| problem("port must be a number from 1 to 65535"))?
                }
                "tls" => {
                    broker.tls = match value {
                        "yes" | "true" | "on" => true,
                        "no" | "false" | "off" => false,
                        _ => return Err(problem("tls must be yes or no")),
                    }
                }
                "username" => broker.username = value.to_owned(),
                "password" => broker.password = value.to_owned(),
                "discovery_prefix" => broker.discovery_prefix = value.trim_matches('/').to_owned(),
                unknown => return Err(problem(&format!("unknown setting `{unknown}`"))),
            }
        }
        if broker.host.is_empty() {
            return Ok(None);
        }
        if broker.port == 0 {
            broker.port = if broker.tls { Self::TLS_PORT } else { Self::PORT };
        }
        if broker.discovery_prefix.is_empty() {
            broker.discovery_prefix = Self::DISCOVERY_PREFIX.to_owned();
        }
        Ok(Some(broker))
    }

    /// The broker in the file at `path`; `None` when there's no file or no host in it.
    pub fn load(path: &Path) -> Result<Option<Broker>, String> {
        match fs::read_to_string(path) {
            Ok(text) => Self::parse(&text).map_err(|problem| format!("{}: {problem}", path.display())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(format!("{}: {error}", path.display())),
        }
    }
}

/// This computer's device ID, from the file at `path`, made up and saved there the first
/// time. Home Assistant knows the light by this ID, so it has to stay the same from then on.
pub fn saved_id(path: &Path) -> io::Result<String> {
    // An ID becomes part of MQTT topics, where `/`, `+` and `#` have meanings of their own.
    let usable = |id: &str| !id.is_empty() && id.len() <= 32 && id.bytes().all(|byte| byte.is_ascii_alphanumeric());
    match fs::read_to_string(path) {
        Ok(saved) if usable(saved.trim()) => return Ok(saved.trim().to_owned()),
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let mut random = [0u8; 4];
    fs::File::open("/dev/urandom")?.read_exact(&mut random)?;
    let id: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
    }
    fs::write(path, format!("{id}\n"))?;
    Ok(id)
}
