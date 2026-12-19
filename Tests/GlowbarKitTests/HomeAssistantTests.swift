@testable import GlowbarKit
import Foundation
import Testing

private let device = HomeAssistantDevice(id: "abc123", name: "Glowbar on Test Mac", softwareVersion: "1.1.0")

private func json(_ message: MQTTMessage) throws -> [String: Any] {
    try #require(try JSONSerialization.jsonObject(with: message.payload) as? [String: Any])
}

private func command(_ string: String, topic: String = device.commandTopic) -> MQTTMessage {
    MQTTMessage(topic: topic, string: string)
}

@Test func lightDiscovery() throws {
    let messages = device.discoveryMessages()
    let light = try #require(messages.first { $0.topic == "homeassistant/light/glowbar_abc123/light/config" })
    #expect(light.retain)
    let config = try json(light)
    #expect(config["schema"] as? String == "json")
    #expect(config["name"] is NSNull)
    #expect(config["unique_id"] as? String == "glowbar_abc123_light")
    #expect(config["command_topic"] as? String == "glowbar/abc123/set")
    #expect(config["state_topic"] as? String == "glowbar/abc123/state")
    #expect(config["brightness_scale"] as? Int == 10)
    #expect(config["supported_color_modes"] as? [String] == ["rgb"])
    let effects = try #require(config["effect_list"] as? [String])
    #expect(effects.count == 15)
    #expect(!effects.contains("Off"))
    #expect(config["availability_mode"] as? String == "all")
    #expect(
        config["availability"] as? [[String: String]] == [
            ["topic": "glowbar/abc123/status"], ["topic": "glowbar/abc123/monitor"],
        ])
    let deviceInfo = try #require(config["device"] as? [String: Any])
    #expect(deviceInfo["identifiers"] as? [String] == ["glowbar_abc123"])
    #expect(deviceInfo["sw_version"] as? String == "1.1.0")
}

@Test func speedDiscovery() throws {
    let speed = try #require(device.discoveryMessages().first { $0.topic == "homeassistant/number/glowbar_abc123/speed/config" })
    let config = try json(speed)
    #expect(config["command_topic"] as? String == "glowbar/abc123/speed/set")
    #expect(config["min"] as? Int == 1)
    #expect(config["max"] as? Int == 6)
    #expect(config["value_template"] as? String == "{{ value_json.speed }}")
}

@Test func customDiscoveryPrefix() {
    let custom = HomeAssistantDevice(id: "x", name: "n", discoveryPrefix: "ha")
    #expect(custom.discoveryMessages().allSatisfy { $0.topic.hasPrefix("ha/") })
    #expect(custom.homeAssistantStatusTopic == "ha/status")
}

@Test func availabilityAndWillAreRetained() {
    #expect(device.will == MQTTMessage(topic: "glowbar/abc123/status", string: "offline", retain: true))
    #expect(device.macAvailability(online: true) == MQTTMessage(topic: "glowbar/abc123/status", string: "online", retain: true))
    #expect(device.monitorAvailability(connected: false) == MQTTMessage(topic: "glowbar/abc123/monitor", string: "offline", retain: true))
}

@Test func stateWhenOn() throws {
    let settings = LightingSettings(effect: .pulse, color: RGB(red: 1, green: 2, blue: 3), speed: 4, brightness: 7)
    let message = device.stateMessage(settings)
    #expect(message.retain)
    #expect(
        String(decoding: message.payload, as: UTF8.self)
            == #"{"brightness":7,"color":{"b":3,"g":2,"r":1},"color_mode":"rgb","effect":"Pulse","speed":4,"state":"ON"}"#)
}

@Test func stateWhenOff() {
    let message = device.stateMessage(LightingSettings(effect: .off, speed: 2))
    #expect(String(decoding: message.payload, as: UTF8.self) == #"{"speed":2,"state":"OFF"}"#)
}

@Test func turnOffAndBackOnRestoresLastEffect() throws {
    let lit = LightingSettings(effect: .meteor, speed: 5)
    let off = try #require(device.settings(applying: command(#"{"state":"OFF"}"#), to: lit, lastLitEffect: .meteor))
    #expect(off.effect == .off)
    #expect(off.speed == 5)
    let on = try #require(device.settings(applying: command(#"{"state":"ON"}"#), to: off, lastLitEffect: .meteor))
    #expect(on == lit)
}

@Test func commandSetsEffectBrightnessAndColor() throws {
    let message = command(#"{"state":"ON","effect":"Double Flash","brightness":3,"color":{"r":10,"g":20,"b":30}}"#)
    let settings = try #require(device.settings(applying: message, to: LightingSettings(), lastLitEffect: .staticColor))
    #expect(settings == LightingSettings(effect: .doubleFlash, color: RGB(red: 10, green: 20, blue: 30), brightness: 3))
}

@Test func colorOnFixedColorEffectSwitchesToStatic() throws {
    let wave = LightingSettings(effect: .rainbowWave)
    let message = command(#"{"state":"ON","color":{"r":0,"g":0,"b":255}}"#)
    let settings = try #require(device.settings(applying: message, to: wave, lastLitEffect: .rainbowWave))
    #expect(settings.effect == .staticColor)
    #expect(settings.color == RGB(red: 0, green: 0, blue: 255))
}

@Test func outOfRangeValuesAreClamped() throws {
    let message = command(#"{"state":"ON","brightness":0,"color":{"r":300,"g":-4,"b":12.6}}"#)
    let settings = try #require(device.settings(applying: message, to: LightingSettings(), lastLitEffect: .staticColor))
    #expect(settings.brightness == 1)
    #expect(settings.color == RGB(red: 255, green: 0, blue: 13))

    // Numbers no Int can hold are still just out of range.
    let huge = command(#"{"state":"ON","brightness":1e30,"color":{"r":1e30,"g":-1e30,"b":0}}"#)
    let clamped = try #require(device.settings(applying: huge, to: LightingSettings(), lastLitEffect: .staticColor))
    #expect(clamped.brightness == 10)
    #expect(clamped.color == RGB(red: 255, green: 0, blue: 0))
}

@Test func speedCommand() throws {
    let topic = device.speedCommandTopic
    #expect(
        try #require(device.settings(applying: command("4.0", topic: topic), to: LightingSettings(), lastLitEffect: .staticColor)).speed
            == 4)
    #expect(
        try #require(device.settings(applying: command("9", topic: topic), to: LightingSettings(), lastLitEffect: .staticColor)).speed == 6)
    #expect(device.settings(applying: command("fast", topic: topic), to: LightingSettings(), lastLitEffect: .staticColor) == nil)
    #expect(
        try #require(device.settings(applying: command("1e30", topic: topic), to: LightingSettings(), lastLitEffect: .staticColor)).speed
            == 6)
    // Swift reads these as numbers, but they aren't speeds.
    for notASpeed in ["nan", "inf", "-inf", "1e999"] {
        #expect(device.settings(applying: command(notASpeed, topic: topic), to: LightingSettings(), lastLitEffect: .staticColor) == nil)
    }
}

@Test func ignoresInvalidOrUnrelatedMessages() {
    #expect(device.settings(applying: command("not json"), to: LightingSettings(), lastLitEffect: .staticColor) == nil)
    #expect(device.settings(applying: command("{}", topic: "other/topic"), to: LightingSettings(), lastLitEffect: .staticColor) == nil)
}

@Test func unknownEffectNameKeepsCurrentEffect() throws {
    let message = command(#"{"state":"ON","effect":"Disco"}"#)
    let settings = try #require(device.settings(applying: message, to: LightingSettings(effect: .flash), lastLitEffect: .flash))
    #expect(settings.effect == .flash)
}

// MARK: - Bridge

// Drives HomeAssistantBridge with a fake MQTT client, a fake monitor and in-memory stores:
// no broker, no keychain, no user defaults.

/// Plays the broker connection. Like `MQTTClient`, it drops publishes unless connected.
@MainActor
private final class FakeMQTTClient: MQTTPublisher {
    let configuration: MQTTClient.Configuration
    var onStateChange: ((MQTTClient.State) -> Void)?
    var onConnect: (() -> Void)?
    var onMessage: ((MQTTMessage) -> Void)?
    private(set) var isStarted = false
    private(set) var isConnected = false
    private(set) var farewells: [MQTTMessage?] = []
    private(set) var subscriptions: [[String]] = []
    var published: [MQTTMessage] = []

    init(configuration: MQTTClient.Configuration) { self.configuration = configuration }

    func start() {
        isStarted = true
        onStateChange?(.connecting)
    }

    func stop(farewell: MQTTMessage?) {
        farewells.append(farewell)
        isStarted = false
        isConnected = false
        onStateChange?(.stopped)
    }

    func publish(_ message: MQTTMessage) {
        if isConnected { published.append(message) }
    }

    func subscribe(_ topics: [String]) {
        if isConnected { subscriptions.append(topics) }
    }

    /// The broker accepts the client, if it was started.
    func connect() {
        guard isStarted else { return }
        isConnected = true
        onStateChange?(.connected)
        onConnect?()
    }

    func receive(_ message: MQTTMessage) { onMessage?(message) }
}

private final class FakeBrokerPasswords: BrokerPasswordStore, @unchecked Sendable {
    private let lock = NSLock()
    private var stored: String?
    private var readCount = 0

    init(_ stored: String?) { self.stored = stored }

    var password: String? { lock.withLock { stored } }
    var reads: Int { lock.withLock { readCount } }

    func read() -> String? {
        lock.withLock {
            readCount += 1
            return stored
        }
    }

    func write(_ password: String) { lock.withLock { stored = password.isEmpty ? nil : password } }
}

@MainActor
private final class BridgeHarness {
    let clock = TestClock()
    let monitor = FakeControllerSource()
    let store = InMemorySettingsStore()
    let passwords: FakeBrokerPasswords
    private(set) var clients: [FakeMQTTClient] = []
    private(set) var session: LightingSession!
    private(set) var bridge: HomeAssistantBridge!
    private var clientMade: CheckedContinuation<Void, Never>?

    /// The bridge's latest client; records an issue (rather than crashing) if it has none.
    var client: FakeMQTTClient {
        if let client = clients.last { return client }
        Issue.record("The bridge hasn't made a client")
        return FakeMQTTClient(configuration: .init(host: "", port: 0, clientID: ""))
    }

    /// Starts from settings an earlier version of the app saved, under the same keys.
    init(
        username: String = "", password: String? = nil, deviceID: String? = "abc123",
        lighting: (settings: LightingSettings, lastLitEffect: Effect)? = nil
    ) {
        passwords = FakeBrokerPasswords(password)
        let configuration =
            #"{"enabled":true,"host":"broker.test","port":1883,"useTLS":false,"#
            + #""username":"\#(username)","discoveryPrefix":"homeassistant"}"#
        store.values["homeAssistant"] = Data(configuration.utf8)
        store.values["homeAssistantDeviceID"] = deviceID
        if let lighting {
            store.values["lightingSettings"] = try? JSONEncoder().encode(lighting.settings)
            store.values["lastLitEffect"] = lighting.lastLitEffect.rawValue
        }
        makeBridge()
    }

    /// A new session and bridge on the same stores, as after relaunching the app.
    func makeBridge() {
        session = LightingSession(source: monitor, store: store, clock: clock)
        bridge = HomeAssistantBridge(
            session: session,
            store: store,
            passwords: passwords,
            computerName: { "Test Mac" },
            softwareVersion: "1.1.0",
            clientFactory: { [unowned self] configuration in
                let client = FakeMQTTClient(configuration: configuration)
                clients.append(client)
                wakeClientWaiter()
                return client
            }
        )
        session.start()
        bridge.start()
    }

    /// Waits until the bridge has made `count` clients, as it does once it has read the
    /// password off the main actor. Gives up when the test is cancelled (its time limit).
    func waitForClient(count: Int) async {
        while clients.count < count, !Task.isCancelled {
            await withTaskCancellationHandler {
                await withCheckedContinuation { clientMade = $0 }
            } onCancel: {
                Task { @MainActor in self.wakeClientWaiter() }
            }
        }
    }

    private func wakeClientWaiter() {
        clientMade?.resume()
        clientMade = nil
    }
}

/// What the bridge publishes whenever it (re)connects, in order.
private func announcement(monitorConnected: Bool, settings: LightingSettings = LightingSettings()) -> [MQTTMessage] {
    var messages = device.discoveryMessages()
    messages.append(device.macAvailability(online: true))
    messages.append(device.monitorAvailability(connected: monitorConnected))
    messages.append(device.stateMessage(settings))
    return messages
}

@MainActor @Test func connectingAnnouncesAndMonitorAvailabilityFollowsThePlug() {
    let harness = BridgeHarness()
    // The broker publishes the will if the Mac drops off without saying goodbye.
    #expect(harness.client.configuration.will == device.will)
    harness.client.connect()
    #expect(harness.client.subscriptions == [device.commandTopics])
    #expect(harness.client.published == announcement(monitorConnected: false))
    #expect(harness.bridge.status == .connected)

    harness.client.published = []
    harness.monitor.plug(FakeController())
    harness.monitor.unplug()
    #expect(
        harness.client.published == [
            device.monitorAvailability(connected: true), device.monitorAvailability(connected: false),
        ])
}

@MainActor @Test func sleepSaysGoodbyeAndWakeReconnects() {
    let harness = BridgeHarness()
    harness.client.connect()

    harness.bridge.macWillSleep()
    #expect(harness.client.farewells == [device.macAvailability(online: false)])
    #expect(harness.bridge.status == .off)

    harness.bridge.macDidWake()
    harness.client.published = []
    harness.client.connect()
    #expect(harness.client.published == announcement(monitorConnected: false))
}

@MainActor @Test(arguments: [(HomeAssistantDevice.onlinePayload, true), (HomeAssistantDevice.offlinePayload, false)])
func homeAssistantComingOnlineGetsAFreshAnnouncement(payload: String, announces: Bool) {
    let harness = BridgeHarness()
    harness.client.connect()
    harness.client.published = []

    harness.client.receive(MQTTMessage(topic: "homeassistant/status", string: payload))
    #expect(harness.client.published == (announces ? announcement(monitorConnected: false) : []))
    #expect(harness.client.subscriptions.count == (announces ? 2 : 1))
}

@MainActor
@Test(
    arguments: [
        (#"{"state":"ON","effect":"Meteor","brightness":4}"#, nil, LightingSettings(effect: .meteor, brightness: 4)),
        // Plain "on" brings back the last effect that was lit.
        (#"{"state":"ON"}"#, (LightingSettings(effect: .off, brightness: 4), .pulse), LightingSettings(effect: .pulse, brightness: 4)),
    ] as [(String, (settings: LightingSettings, lastLitEffect: Effect)?, LightingSettings)])
func commandWhileUnpluggedIsSavedEchoedAndSentOnPlug(
    command: String, saved: (settings: LightingSettings, lastLitEffect: Effect)?, requested: LightingSettings
) {
    let harness = BridgeHarness(lighting: saved)
    harness.client.connect()
    harness.client.published = []

    harness.client.receive(MQTTMessage(topic: device.commandTopic, string: command))
    #expect(harness.session.settings == requested)
    #expect(harness.client.published == [device.stateMessage(requested)])

    let controller = FakeController()
    harness.monitor.plug(controller)
    #expect(controller.applied == [requested])

    harness.makeBridge()  // relaunch
    #expect(harness.session.settings == requested)
}

@MainActor @Test func configurationAndDeviceIDPersistInTheStore() throws {
    let harness = BridgeHarness(deviceID: nil)
    let id = try #require(harness.store.values["homeAssistantDeviceID"] as? String)
    #expect(id.count == 8)
    #expect(harness.client.configuration.clientID == "glowbar-\(id)")

    let changed = HomeAssistantBridge.Configuration(enabled: true, host: "other.test", port: 8883, useTLS: true)
    harness.bridge.update(changed, password: "")
    #expect(harness.client.configuration.host == "other.test")

    harness.makeBridge()  // relaunch
    #expect(harness.bridge.configuration == changed)
    #expect(harness.client.configuration.clientID == "glowbar-\(id)")
}

@MainActor @Test(.timeLimit(.minutes(1))) func passwordIsReadOnlyWhenALoginIsSetUp() async throws {
    let anonymous = BridgeHarness(password: "unused")
    #expect(anonymous.passwords.reads == 0)
    #expect(try #require(anonymous.clients.last).configuration.password == "")

    let login = BridgeHarness(username: "glowbar", password: "secret")
    await login.waitForClient(count: 1)
    let client = try #require(login.clients.last)
    #expect(client.configuration.username == "glowbar")
    #expect(client.configuration.password == "secret")

    login.bridge.update(login.bridge.configuration, password: "changed")
    #expect(login.passwords.password == "changed")
    #expect(try #require(login.clients.last).configuration.password == "changed")
}
