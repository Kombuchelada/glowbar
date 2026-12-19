# Design decisions

Short records of the decisions that shape Glowbar: the context, what was decided, the
alternatives rejected, and the consequences. Each one links the pull requests it came from.

| # | Decision |
| --- | --- |
| [0001](0001-no-dependencies.md) | No third-party dependencies: a hand-written MQTT client and hand-rolled CLI parsing |
| [0002](0002-pure-encoder-thin-transport.md) | A pure report encoder, kept apart from the USB transport |
| [0003](0003-firmware-check-first.md) | Check the firmware before sending anything |
| [0004](0004-restore-on-every-connect.md) | Send the saved settings every time the controller connects |
| [0005](0005-laptop-first-home-assistant.md) | Home Assistant availability built for laptops |
| [0006](0006-signed-notarized-distribution.md) | Signed, notarized releases through Homebrew, a .pkg and a zip |
| [0007](0007-linux-tool-in-rust.md) | The Linux tool is its own Rust implementation, held to the Swift one by shared report vectors |
| [0008](0008-linux-window-drawn-on-the-cpu.md) | The Linux window is a program of its own, drawn on the CPU |
| [0009](0009-linux-packages-and-repositories.md) | Linux packages from one binary, served from a shared, signed repository |

To add one, take the next number and keep it short. A decision earns a record when it's hard
to undo, would surprise a reader of the code, and came from a real trade-off.
