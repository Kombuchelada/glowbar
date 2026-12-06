# A pure report encoder, kept apart from the USB transport

Turning lighting settings into bytes is pure code with no IOKit in it. Sending those bytes to
the monitor is a separate, thin layer. Tests pin every byte the encoder produces.

## Context

Every lighting change is a short series of 64-byte HID feature reports
([PROTOCOL.md](../PROTOCOL.md)). A wrong byte sends the monitor's lighting controller a
command it wasn't meant to get. Tests can't use a real monitor: a developer's monitor is often
plugged in while tests run, and a test must never change its lighting.

## Decision

- **`LightingProtocol.swift`** holds the interface: `ReportBuilder` turns `LightingSettings`
  (effect, color, speed, brightness) into report bytes, and `ControllerInfo` parses the
  controller's info reply. It imports Foundation only.
- **`MonitorLighting.swift`** holds the transport: `LightingControllerBrowser` finds controllers
  with `IOHIDManager` and tracks hot-plug, and `HIDLightingController` opens one and sends
  reports with `IOHIDDeviceSetReport`. Both sit behind small protocols (`LightingControllerSource`,
  `LightingController`), so tests drive the logic above them with fakes (#19).
- The app and the CLI share both through the `GlowbarKit` library, so they send exactly the
  same bytes.
- `ReportBuilderTests` pins the bytes of every effect report and of the session reports.

## Alternatives rejected

- **Building reports inside the IOKit code.** Then the only way to check a report is to send
  it to a monitor.
- **Testing only through a fake HID layer, with no byte-level tests.** Tests would check calls
  instead of bytes, and a change to the bytes could pass unnoticed.

## Consequences

- A change to any byte shows up as a failing test and a reviewable diff, without hardware.
- `PROTOCOL.md` points at the encoder for exact values, so the code is the one source of truth.
- Whether the right bytes give the right light is still checked on a real monitor, by the
  maintainer ([HOW_IT_WAS_BUILT.md](../HOW_IT_WAS_BUILT.md)).
- The transport and the app logic above it (restoring settings, debouncing) had no tests.
  [#9](https://github.com/Kombuchelada/glowbar/issues/9) puts a seam between them, so tests
  drive a fake controller and nothing a test starts can open a real device.
