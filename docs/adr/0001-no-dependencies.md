# No third-party dependencies

Glowbar uses only Apple's frameworks. `Package.swift` declares no package dependencies: the
Home Assistant support has its own small MQTT 3.1.1 client, and the CLI parses its arguments
by hand.

## Context

Glowbar is a small menu bar utility. It talks to one USB device and, if you turn on
Home Assistant, to one MQTT broker. It ships as a signed, notarized binary
([0006](0006-signed-notarized-distribution.md)), so any package it pulls in is code the
maintainer signs, ships and has to keep up to date.

## Decision

- **Apple frameworks only:** IOKit for the USB controller, Network for the broker connection,
  SwiftUI and AppKit for the panel, ServiceManagement for Open at Login, Security for the
  keychain, and SystemConfiguration for the computer name.
- **A hand-written MQTT client** ([#1](https://github.com/Kombuchelada/glowbar/pull/1)), split
  in two:
  - `MQTTPacket.swift` is pure encoding and decoding of the packets Glowbar needs: CONNECT
    with a QoS 1 last will, PUBLISH and SUBSCRIBE at QoS 0, PUBACK for QoS 1 messages it
    receives, PINGREQ, and the broker's replies.
  - `MQTTClient.swift` keeps one `NWConnection` alive, with TLS, keep-alive pings and
    reconnects ([0005](0005-laptop-first-home-assistant.md)).
- **Hand-rolled CLI parsing:** four commands and three flags in `Sources/glowbar/main.swift`.

## Alternatives rejected

- **An MQTT package.** The full-featured Swift clients bring a networking stack and a
  dependency tree to send a handful of small packets. Glowbar needs no QoS 2, no
  MQTT 5, no persistent sessions, and no message store.
- **swift-argument-parser.** It's the standard choice, but four commands don't need it, and it
  would be the only dependency in the package.

## Consequences

- Builds need nothing but a Swift toolchain: no package resolution, and the Command Line Tools
  are enough.
- Everything that ships is Glowbar's own code or Apple's.
- The MQTT client is Glowbar's to maintain. `MQTTPacketTests` pins its packet bytes, and
  [#9](https://github.com/Kombuchelada/glowbar/issues/9) adds tests for its connection
  lifecycle.
- If Glowbar ever needs more of MQTT than the subset above, adopting a package is the better
  move than growing the client.
