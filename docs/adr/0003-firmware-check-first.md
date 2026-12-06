# Check the firmware before sending anything

Before the first effect of a session, Glowbar reads the controller's firmware version and
sends nothing more unless the firmware uses the FO-series command set.

## Context

Glowbar finds the lighting controller by its USB vendor ID, product ID and usage page. Those
IDs don't say which command set the firmware speaks, and AORUS monitors with older lighting
firmware use a different one. Glowbar is only tested on one monitor, and it runs on other
people's monitors.

## Decision

- `HIDLightingController.apply` starts each session with the read-only info query (`CC 60`, then
  GetFeature) and parses the reply into `ControllerInfo`.
- It goes on only when `ControllerInfo.isFOSeries` is true (`fw[2] == 4 || fw[0] == 1`, as
  [PROTOCOL.md](../PROTOCOL.md) says). Otherwise it throws `unsupportedFirmware`, and the panel
  and CLI show that message.
- `glowbar info` runs the same query and prints the result without sending any command, so
  owners of other monitors can check theirs and
  [file a compatibility report](https://github.com/Kombuchelada/glowbar/issues/new?template=monitor-report.yml).

## Alternatives rejected

- **Trusting the USB IDs.** They'd let FO-series commands reach firmware that expects
  something else.
- **An allowlist of monitor names.** It would refuse FO-series monitors that haven't been
  tested but work. The display name isn't always available when the controller appears either:
  over USB-C, the controller can show up before macOS lists the display
  ([#3](https://github.com/Kombuchelada/glowbar/pull/3)).

## Consequences

- Other FO-series monitors probably work out of the box, and the README says so.
- An unsupported monitor fails safe, with a clear message, after one read-only query.
- Each session costs one extra round trip before the first effect.
- Supporting the older command set later means a second encoder behind the same check, not a
  change to this one.
