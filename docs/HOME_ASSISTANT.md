# Home Assistant

Glowbar publishes the light bar to Home Assistant with
[MQTT discovery](https://www.home-assistant.io/integrations/mqtt/#mqtt-discovery), on macOS
and on Linux. It needs an MQTT broker that Home Assistant also uses, such as the Mosquitto
broker add-on. Glowbar has an MQTT client built in on both systems, so there's nothing else
to install on the computer.

The Mac app and the Linux version publish the same device with the same topics, so everything
below the setup applies to both.

## Setup

### On macOS

Click the **house** button in Glowbar's panel to open the settings:

| Setting | Notes |
| --- | --- |
| Host, Port | The broker, for example `homeassistant.local` and `1883` |
| Use TLS | For brokers with a certificate trusted by macOS (usually port `8883`) |
| Username, Password | The broker login. The password is stored in your login keychain |
| Discovery prefix | `homeassistant` unless you changed it in Home Assistant's MQTT settings |

### On Linux

The broker goes in `~/.config/glowbar/home-assistant.conf`, which the background service
(the tray icon or `glowbar daemon`) reads, and reads again whenever it changes:

```sh
install -m 600 /dev/null ~/.config/glowbar/home-assistant.conf    # only you can read it
```

```text
host = homeassistant.local
username = glowbar
password = the broker login's password
```

| Setting | Notes |
| --- | --- |
| `host`, `port` | The broker. `host` is all the file needs; `port` is `1883`, or `8883` with TLS |
| `tls = yes` | For brokers with a certificate your system trusts |
| `username`, `password` | The broker login. Keep the file readable by you alone: Glowbar's log says so when a file with a password isn't |
| `discovery_prefix` | `homeassistant` unless you changed it in Home Assistant's MQTT settings |

`glowbar home-assistant` tries the connection once, without touching the monitor, and says
what went wrong if it fails. [LINUX.md](LINUX.md#home-assistant) has more on the Linux side.

## Entities

Each computer gets its own device, **Glowbar on <computer name>**:

- **Light** (JSON schema): on/off, RGB color, brightness (10 levels) and every effect except
  Off. Turning the light off selects Glowbar's Off effect. Turning it on again restores the last
  effect. Picking a color while the effect uses the monitor's built-in colors (Wave, Scanner and
  so on) switches to Static, so the color shows up.
- **Speed** (number, 1–6).

Glowbar and Home Assistant stay in sync both ways: a change made in the Mac panel, in the
Linux window or tray menu, or with `glowbar set` on Linux shows up in Home Assistant, and a
change made in Home Assistant shows up in Glowbar.

## When the computer or monitor goes away

The light is available only while both of these are `online` (`availability_mode: all`):

| Topic | Goes `offline` when |
| --- | --- |
| `glowbar/<id>/status` | Glowbar quits, the computer sleeps or leaves the network (MQTT last will), or the connection is turned off |
| `glowbar/<id>/monitor` | The monitor's USB upstream cable is unplugged |

While unavailable, Home Assistant shows the light as *unavailable* rather than off. Lighting
changes made while the monitor is unplugged are saved and sent when it's plugged in again.

If the broker can't be reached, Glowbar retries in the background, backing off to once a
minute, without showing alerts. The two systems differ in two details:

| | macOS | Linux |
| --- | --- | --- |
| Going to sleep | Says `offline` before the Mac sleeps | Doesn't; the broker marks it `offline` once it has heard nothing for 45 seconds |
| Retrying the broker | At once when the network changes, then less often | After 2 seconds, then less often |

On Linux the service's log (`journalctl --user -u glowbar`) has a line for each time it
connects or can't.

## Topics

`<id>` is a random identifier created once per computer. On Linux it's kept in
`~/.config/glowbar/home-assistant-id`: keep that file when you reinstall, or Home Assistant
sees a new device.

| Topic | Direction | Payload |
| --- | --- | --- |
| `homeassistant/light/glowbar_<id>/light/config` | Glowbar → HA | Light discovery (retained) |
| `homeassistant/number/glowbar_<id>/speed/config` | Glowbar → HA | Speed discovery (retained) |
| `glowbar/<id>/state` | Glowbar → HA | `{"state":"ON","effect":"Pulse","brightness":7,"color_mode":"rgb","color":{"r":255,"g":66,"b":0},"speed":3}` (retained) |
| `glowbar/<id>/set` | HA → Glowbar | JSON light command: `state`, `effect`, `brightness` (1–10), `color` |
| `glowbar/<id>/speed/set` | HA → Glowbar | `1`–`6` |
| `glowbar/<id>/status`, `glowbar/<id>/monitor` | Glowbar → HA | `online` / `offline` (retained) |
| `homeassistant/status` | HA → Glowbar | On `online`, Glowbar publishes discovery and state again |

To remove the device from Home Assistant, turn off the connection in Glowbar (on the Mac, in
the panel; on Linux, delete `home-assistant.conf`), then delete the device on the MQTT
integration page.
