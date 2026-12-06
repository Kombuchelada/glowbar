# Home Assistant availability built for laptops

The light bar shows in Home Assistant as *unavailable*, never as an error, whenever the Mac or
the monitor isn't there, and Glowbar reconnects to the broker quietly in the background.

## Context

Glowbar mostly runs on laptops. They sleep, change networks, and get unplugged from the
monitor, and the lighting controller is reachable only while the monitor's USB cable is in
the Mac. An integration that reports errors or a stale "on" every time the lid closes is
worse than none ([#1](https://github.com/Kombuchelada/glowbar/pull/1)).

## Decision

- **Two availability topics**, with `availability_mode: all`
  ([HOME_ASSISTANT.md](../HOME_ASSISTANT.md)):
  - `glowbar/<id>/status` is the Mac. Glowbar publishes `offline` before the Mac sleeps, and
    the broker publishes the MQTT last will if Glowbar vanishes without saying goodbye.
  - `glowbar/<id>/monitor` is the monitor. It follows the controller's presence.
- **Never give up, never alert.** `MQTTClient` retries after 2 seconds, doubling up to once a
  minute, and resets the delay after a successful connection. It retries at once when the
  network changes and reconnects when a ping goes unanswered. The settings window shows the
  state; nothing pops up.
- **Leave without a DISCONNECT packet,** so the broker also publishes the last will.
- **Commands still count while the monitor is unplugged:** they update the saved settings,
  which are sent at the next connect ([0004](0004-restore-on-every-connect.md)).
- When Home Assistant restarts (`homeassistant/status` reads `online`), Glowbar publishes
  discovery and state again.

## Alternatives rejected

- **One availability topic.** Home Assistant couldn't tell a sleeping Mac from an unplugged
  monitor, and the light would look controllable with no monitor attached.
- **The last will alone.** The broker publishes it only after the keep-alive runs out, so a
  sleeping Mac would look online for most of a minute.
- **Showing connection errors.** On a laptop, an unreachable broker is normal, and an alert at
  every lid close is noise.

## Consequences

- Home Assistant support is off by default, and nothing connects until it's turned on.
- Each Mac is its own device, with a random ID created once.
- The broker password lives in the login keychain. An ad-hoc signed build asks for keychain
  access after each update, so Glowbar reads it off the main thread to keep the panel usable.
- The lifecycle rules above are tested from [#9](https://github.com/Kombuchelada/glowbar/issues/9)
  on, with the connection behind a seam and no real broker.
