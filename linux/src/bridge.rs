//! Keeps the light bar in Home Assistant, when `home-assistant.conf` says where the broker
//! is: one thread holds the MQTT connection, announces the light on it, and saves the
//! settings that commands ask for. As with the tray's menu, saving is all it does about a
//! command: the service loop sees the file change and sends it to the monitor.
//!
//! It follows the Mac app ([ADR 0005](../../docs/adr/0005-laptop-first-availability.md)):
//! an unreachable broker is never an error, only something to try again, and when this
//! process stops, the broker's will for it marks the light unavailable.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, Thread};
use std::time::Duration;

use glowbar::home_assistant::{Broker, Device, Incoming, Message, saved_id};
use glowbar::protocol::{Effect, LightingSettings};
use glowbar::settings;
use rumqttc::{
    Client, ConnectReturnCode, Connection, ConnectionError, Event, LastWill, MqttOptions, Packet, QoS, StateError, SubscribeFilter,
    Transport,
};

/// The wait before trying the broker again: this at first, doubling up to [`LONGEST_RETRY`].
const FIRST_RETRY: Duration = Duration::from_secs(2);
const LONGEST_RETRY: Duration = Duration::from_secs(60);
/// A broker that hasn't answered a connection attempt in this long isn't going to.
const CONNECT_TIMEOUT_SECONDS: u64 = 10;
/// The broker publishes the will when it has heard nothing for one and a half times this.
const KEEP_ALIVE: Duration = Duration::from_secs(30);
/// Room for an announcement and then some; nothing waits for room, it is dropped instead.
const QUEUE: usize = 64;

/// The service loop's end of the bridge.
pub struct Bridge {
    shared: Arc<Shared>,
    thread: Thread,
}

struct Shared {
    settings_path: PathBuf,
    config_path: PathBuf,
    /// Set when the file at `config_path` changed, for the thread to start over from it.
    reload: AtomicBool,
    /// Everything published goes out under this lock, so what Home Assistant hears last is
    /// what was true last.
    state: Mutex<State>,
}

struct State {
    monitor_connected: bool,
    /// The connection, while the broker has accepted it.
    live: Option<(Client, Device)>,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        // Nothing panics while holding the lock, and the state is usable even if it did.
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The saved settings, or the defaults when nothing is saved yet.
    fn settings(&self) -> Result<LightingSettings, String> {
        match settings::load(&self.settings_path) {
            Ok(saved) => Ok(saved.unwrap_or(LightingSettings::new(Effect::StaticColor))),
            Err(error) => Err(format!("Could not read the saved settings: {error}")),
        }
    }
}

/// How to reach the broker is in a file beside the saved settings.
fn config_path(settings_path: &Path) -> PathBuf {
    settings_path.with_file_name("home-assistant.conf")
}

fn publish(client: &Client, message: Message) {
    // Never waits: this runs on the thread that empties the queue, and under the lock.
    if let Err(error) = client.try_publish(message.topic, QoS::AtMostOnce, message.retain, message.payload) {
        eprintln!("Home Assistant: dropped a message ({error})");
    }
}

impl Bridge {
    /// Starts the bridge for the settings at `settings_path`. It connects only once the
    /// file at [`Bridge::config_path`] names a broker.
    pub fn start(settings_path: &Path) -> Bridge {
        let shared = Arc::new(Shared {
            settings_path: settings_path.to_owned(),
            config_path: config_path(settings_path),
            reload: AtomicBool::new(false),
            state: Mutex::new(State { monitor_connected: false, live: None }),
        });
        let thread = thread::spawn({
            let shared = Arc::clone(&shared);
            move || run(&shared)
        });
        Bridge { shared, thread: thread.thread().clone() }
    }

    /// The file that says how to reach the broker; tell [`Bridge::config_changed`] when it
    /// changes.
    pub fn config_path(&self) -> &Path {
        &self.shared.config_path
    }

    /// Whether the monitor's lighting can be reached, each time the service loop looks.
    pub fn monitor(&self, connected: bool) {
        let mut state = self.shared.state();
        if state.monitor_connected != connected {
            state.monitor_connected = connected;
            if let Some((client, device)) = &state.live {
                publish(client, device.monitor_availability(connected));
            }
        }
    }

    /// The saved settings changed, whoever changed them.
    pub fn settings_changed(&self) {
        let state = self.shared.state();
        if let Some((client, device)) = &state.live {
            // An unreadable file is the service loop's to report.
            if let Ok(settings) = self.shared.settings() {
                publish(client, device.state_message(&settings));
            }
        }
    }

    pub fn config_changed(&self) {
        self.shared.reload.store(true, Ordering::SeqCst);
        // Wake the thread wherever it is: waiting to retry, or waiting on the connection,
        // where the "offline" it owes before leaving is something for it to wake up on.
        if let Some((client, device)) = &self.shared.state().live {
            publish(client, device.availability(false));
        }
        self.thread.unpark();
    }
}

fn run(shared: &Shared) {
    loop {
        // Cleared before reading the file: a change after this point sets it again.
        shared.reload.store(false, Ordering::SeqCst);
        match configuration(&shared.config_path) {
            Ok(Some((broker, device))) => connection(shared, &broker, &device),
            Ok(None) => {}
            Err(problem) => eprintln!("Home Assistant: {problem}"),
        }
        while !shared.reload.load(Ordering::SeqCst) {
            thread::park();
        }
    }
}

/// The broker to connect to and the device to be there, or `None` when Home Assistant isn't
/// set up.
fn configuration(path: &Path) -> Result<Option<(Broker, Device)>, String> {
    let Some(broker) = Broker::load(path)? else { return Ok(None) };
    if !broker.password.is_empty() && fs::metadata(path).is_ok_and(|file| file.permissions().mode() & 0o077 != 0) {
        eprintln!("Home Assistant: {} holds a password and other users can read it; `chmod 600` it.", path.display());
    }
    let id_path = path.with_file_name("home-assistant-id");
    let id = saved_id(&id_path).map_err(|error| format!("Could not keep this computer's ID in {}: {error}", id_path.display()))?;
    let computer = fs::read_to_string("/proc/sys/kernel/hostname").map(|name| name.trim().to_owned()).unwrap_or_default();
    let device = Device {
        id,
        name: if computer.is_empty() { "Glowbar".to_owned() } else { format!("Glowbar on {computer}") },
        discovery_prefix: broker.discovery_prefix.clone(),
        software_version: Some(env!("CARGO_PKG_VERSION").to_owned()),
    };
    Ok(Some((broker, device)))
}

/// A connection to `broker` under the name `client_id`, not yet opened: the first
/// [`receive`] does that.
fn connect(broker: &Broker, client_id: String, will: Option<Message>) -> (Client, Connection) {
    let mut options = MqttOptions::new(client_id, &broker.host, broker.port);
    options.set_keep_alive(KEEP_ALIVE);
    if let Some(will) = will {
        // At QoS 1, so the broker reliably delivers "offline" to Home Assistant.
        options.set_last_will(LastWill::new(will.topic, will.payload, QoS::AtLeastOnce, will.retain));
    }
    if !broker.username.is_empty() {
        options.set_credentials(&broker.username, &broker.password);
    }
    if broker.tls {
        options.set_transport(Transport::tls_with_default_config());
    }
    let (client, mut connection) = Client::new(options, QUEUE);
    connection.eventloop.network_options.set_connection_timeout(CONNECT_TIMEOUT_SECONDS);
    (client, connection)
}

/// `glowbar home-assistant`: tries the connection that `home-assistant.conf` describes, once,
/// and says how it went. It connects under a name of its own, beside a running service
/// instead of in its place, and publishes nothing.
pub fn check(settings_path: &Path) -> Result<String, String> {
    let config_path = config_path(settings_path);
    let Some((broker, device)) = configuration(&config_path)? else {
        return Err(format!(
            "Home Assistant isn't set up. Name its MQTT broker in {}:\n\n  host = homeassistant.local\n  username = glowbar\n  password = ...",
            config_path.display()
        ));
    };
    let login = if broker.username.is_empty() { "without logging in".to_owned() } else { format!("as user {}", broker.username) };
    let at = format!("{}:{}{}", broker.host, broker.port, if broker.tls { " (TLS)" } else { "" });
    let (_client, mut connection) = connect(&broker, format!("glowbar-check-{}", device.id), None);
    loop {
        match receive(&mut connection) {
            Ok(Event::Incoming(Packet::ConnAck(_))) => break,
            Ok(_) => {}
            Err(reason) => return Err(format!("Could not connect to the broker at {at} {login}. {reason}.")),
        }
    }
    Ok(format!(
        "Connected to the broker at {at} {login}.\n\
         While `glowbar daemon` or `glowbar tray` runs, Home Assistant shows the light as \"{}\" (topics under glowbar/{}).",
        device.name, device.id
    ))
}

/// Stays connected to `broker` as `device`, trying again for as long as it takes, until the
/// configuration changes.
fn connection(shared: &Shared, broker: &Broker, device: &Device) {
    let (client, mut connection) = connect(broker, format!("glowbar-{}", device.id), Some(device.will()));
    let at = format!("{}:{}", broker.host, broker.port);
    eprintln!("Home Assistant: connecting to the broker at {at} as \"{}\"", device.name);

    let mut retry = FIRST_RETRY;
    // The reason for the latest failure, to say each one once and not on every retry.
    let mut failure = String::new();
    while !shared.reload.load(Ordering::SeqCst) {
        match receive(&mut connection) {
            Ok(Event::Incoming(Packet::ConnAck(_))) => {
                eprintln!("Home Assistant: connected to the broker at {at}");
                retry = FIRST_RETRY;
                failure.clear();
                let mut state = shared.state();
                let topics = device.command_topics().map(|topic| SubscribeFilter::new(topic, QoS::AtMostOnce));
                if let Err(error) = client.try_subscribe_many(topics) {
                    eprintln!("Home Assistant: could not subscribe ({error})");
                }
                announce(shared, &state, &client, device);
                state.live = Some((client.clone(), device.clone()));
            }
            Ok(Event::Incoming(Packet::Publish(message))) => received(shared, &client, device, &message.topic, &message.payload),
            Ok(_) => {}
            Err(reason) => {
                shared.state().live = None;
                if reason != failure {
                    eprintln!("Home Assistant: {reason}; trying again until it works");
                    failure = reason;
                }
                if !shared.reload.load(Ordering::SeqCst) {
                    thread::park_timeout(retry);
                }
                retry = (retry * 2).min(LONGEST_RETRY);
            }
        }
    }
    shared.state().live = None;
    // Dropping the connection closes it without an MQTT goodbye, as the Mac app does, so the
    // broker publishes the will even if the "offline" that woke this thread never left.
    drop(connection);
    eprintln!("Home Assistant: left the broker at {at}");
}

/// The next thing to happen on the connection; connects first when there is no connection.
fn receive(connection: &mut Connection) -> Result<Event, String> {
    match connection.recv() {
        Ok(Ok(event)) => Ok(event),
        Ok(Err(error)) => Err(describe(&error)),
        // Every handle to the connection is gone, which this thread's own handle rules out.
        Err(_) => Err("The connection was closed".to_owned()),
    }
}

fn announce(shared: &Shared, state: &State, client: &Client, device: &Device) {
    match shared.settings() {
        Ok(settings) => device.announcement(&settings, state.monitor_connected).into_iter().for_each(|message| publish(client, message)),
        Err(problem) => eprintln!("Home Assistant: {problem}"),
    }
}

fn received(shared: &Shared, client: &Client, device: &Device, topic: &str, payload: &[u8]) {
    let state = shared.state();
    let current = match shared.settings() {
        Ok(current) => current,
        Err(problem) => return eprintln!("Home Assistant: ignored a command. {problem}"),
    };
    match device.incoming(topic, payload, &current, settings::last_lit_effect(&shared.settings_path)) {
        Incoming::HomeAssistantStarted => announce(shared, &state, client, device),
        Incoming::Command(asked) => {
            if asked != current {
                if let Err(error) = settings::save(&shared.settings_path, &asked) {
                    return eprintln!("Home Assistant: could not save the settings to {}: {error}", shared.settings_path.display());
                }
            }
            // Echoed right away, even if nothing changed, so Home Assistant's display settles.
            publish(client, device.state_message(&asked));
        }
        Incoming::Ignored => {}
    }
}

/// Why the connection failed, for the log.
fn describe(error: &ConnectionError) -> String {
    use std::io::ErrorKind;
    match error {
        ConnectionError::ConnectionRefused(ConnectReturnCode::BadUserNamePassword | ConnectReturnCode::NotAuthorized) => {
            "The broker rejected the username or password".to_owned()
        }
        ConnectionError::ConnectionRefused(code) => format!("The broker refused the connection ({code:?})"),
        ConnectionError::NetworkTimeout => "The broker did not answer".to_owned(),
        ConnectionError::Tls(error) => format!("Could not make a secure connection to the broker ({error})"),
        ConnectionError::MqttState(StateError::AwaitPingResp) => "The broker stopped responding".to_owned(),
        ConnectionError::MqttState(StateError::ConnectionAborted) => "The broker closed the connection".to_owned(),
        ConnectionError::Io(error) | ConnectionError::MqttState(StateError::Io(error)) => match error.kind() {
            ErrorKind::ConnectionRefused => "The broker refused the connection".to_owned(),
            ErrorKind::ConnectionAborted | ErrorKind::ConnectionReset | ErrorKind::UnexpectedEof => {
                "The broker closed the connection".to_owned()
            }
            ErrorKind::NetworkUnreachable | ErrorKind::HostUnreachable => "The broker can't be reached from this network".to_owned(),
            _ => format!("Could not reach the broker ({error})"),
        },
        other => format!("The connection to the broker failed ({other})"),
    }
}
