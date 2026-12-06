# Send the saved settings every time the controller connects

Whenever the lighting controller appears, Glowbar sends the saved settings, even if nothing
changed, and retries briefly if the controller doesn't answer.

## Context

While the Mac's display sleeps, the monitor cuts and restores power to its USB section about
every 30 seconds. The lighting controller forgets its effect at each power cut and boots
showing its factory effect. Glowbar used to send settings only when they had changed while
the monitor was disconnected, so a light bar set to Off lit up for about 5 seconds every 30
seconds, all night ([#5](https://github.com/Kombuchelada/glowbar/pull/5)).

The maintainer found the cycle in system logs, not in the code. Overnight, the Home Assistant
logbook for the light held 2489 entries alternating between off and unavailable about 30
seconds apart, and the Mac's unified log held 1277 USB enumerations of the monitor's audio
device, 1090 of them exactly 30 seconds apart. A live `ioreg` poll showed the controller
present for about 5 seconds out of every 30.

None of the commands in [PROTOCOL.md](../PROTOCOL.md) keeps an effect across a power cut, so
the host has to send it again.

## Decision

- On every connect (at launch, when the cable is plugged in, and at every standby power
  cycle), `LightingSession` sends the saved settings (it was in `AppModel` until #19 moved it
  into `GlowbarKit` with tests).
- If the controller doesn't answer, it tries up to 4 more times, 250 ms apart, and stops if
  the controller has gone or changed.
- Settings are saved on every change, so a change made while the monitor is unplugged, from
  the panel or from Home Assistant, is sent at the next connect.

## Alternatives rejected

- **Sending only settings that changed while disconnected.** That was the old behavior, and it
  is the bug.
- **Re-sending on a timer.** It sends USB traffic all day while the monitor is fine, and the
  bar still lights up until the next tick.

## Consequences

- At each power cycle, the bar returns to the saved effect as soon as the controller accepts
  commands. Only the controller's own boot time shows the factory effect.
- While the display sleeps, Glowbar sends a short session of reports about every 30 seconds.
- At launch, Glowbar replaces whatever the monitor is showing with the saved effect, without
  a user action.
- The restore and retry logic is the behavior most likely to regress, and
  [#9](https://github.com/Kombuchelada/glowbar/issues/9) puts it under test with a fake
  controller and an injected clock.
