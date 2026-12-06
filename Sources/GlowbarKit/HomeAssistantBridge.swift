import Foundation
import Observation

/// What the bridge needs from a broker connection. `MQTTClient` is the real one.
@MainActor
protocol MQTTPublisher: AnyObject {
    var onStateChange: ((MQTTClient.State) -> Void)? { get set }
    var onConnect: (() -> Void)? { get set }
    var onMessage: ((MQTTMessage) -> Void)? { get set }
    func start()
    func stop(farewell: MQTTMessage?)
    /// Dropped unless connected.
    func publish(_ message: MQTTMessage)
    func subscribe(_ topics: [String])
}

extension MQTTClient: MQTTPublisher {}

/// Where the broker password is kept. The app uses the login keychain.
public protocol BrokerPasswordStore: Sendable {
    /// May block (the keychain can wait on an access prompt), so the bridge reads it off the main actor.
    func read() -> String?
    /// An empty password removes the saved one.
    func write(_ password: String)
}

/// Publishes the light bar to Home Assistant over MQTT and applies commands from it.
///
/// Laptops come and go, so nothing here is an error: an unreachable broker is retried quietly,
/// sleep announces the Mac as offline, and an unplugged monitor marks the light unavailable
/// while commands still update the saved settings for the next time it's connected.
@MainActor
@Observable
public final class HomeAssistantBridge {
    public struct Configuration: Codable, Equatable, Sendable {
        public var enabled: Bool
        public var host: String
        public var port: Int
        public var useTLS: Bool
        public var username: String
        public var discoveryPrefix: String

        public init(
            enabled: Bool = false, host: String = "", port: Int = 1883, useTLS: Bool = false,
            username: String = "", discoveryPrefix: String = "homeassistant"
        ) {
            self.enabled = enabled
            self.host = host
            self.port = port
            self.useTLS = useTLS
            self.username = username
            self.discoveryPrefix = discoveryPrefix
        }
    }

    public enum Status: Equatable {
        case off
        case connecting
        case connected
        case retrying(String)
    }

    public private(set) var configuration: Configuration
    public private(set) var status: Status = .off
    /// Loaded from the password store in `start()`.
    public private(set) var password = ""

    @ObservationIgnored private let session: LightingSession
    @ObservationIgnored private let store: any SettingsStore
    @ObservationIgnored private let passwords: any BrokerPasswordStore
    @ObservationIgnored private let computerName: () -> String
    @ObservationIgnored private let softwareVersion: String?
    @ObservationIgnored private let makeClient: @MainActor (MQTTClient.Configuration) -> any MQTTPublisher
    @ObservationIgnored private var client: (any MQTTPublisher)?
    @ObservationIgnored private lazy var device = makeDevice()
    @ObservationIgnored private var isAsleep = false

    @ObservationIgnored private static let configurationKey = "homeAssistant"
    @ObservationIgnored private static let deviceIDKey = "homeAssistantDeviceID"

    /// Mirrors `session`, taking over its `onConnectionChange` and `onSettingsSettled`.
    /// `computerName` names the device in Home Assistant ("Glowbar on …").
    public convenience init(
        session: LightingSession,
        store: any SettingsStore,
        passwords: any BrokerPasswordStore,
        computerName: @escaping () -> String,
        softwareVersion: String?
    ) {
        self.init(
            session: session, store: store, passwords: passwords, computerName: computerName,
            softwareVersion: softwareVersion, clientFactory: { MQTTClient(configuration: $0) }
        )
    }

    init(
        session: LightingSession,
        store: any SettingsStore,
        passwords: any BrokerPasswordStore,
        computerName: @escaping () -> String,
        softwareVersion: String?,
        clientFactory: @escaping @MainActor (MQTTClient.Configuration) -> any MQTTPublisher
    ) {
        configuration =
            store.data(forKey: Self.configurationKey)
            .flatMap { try? JSONDecoder().decode(Configuration.self, from: $0) } ?? Configuration()
        self.session = session
        self.store = store
        self.passwords = passwords
        self.computerName = computerName
        self.softwareVersion = softwareVersion
        makeClient = clientFactory
        session.onConnectionChange = { [weak self] in self?.publishMonitorAvailability() }
        session.onSettingsSettled = { [weak self] in self?.publishState() }
    }

    public func start() {
        // Only touch the keychain if a login was set up.
        guard !configuration.username.isEmpty else { return reconnect() }
        let passwords = passwords
        Task {
            // Reading can wait on a keychain access prompt (after every update of an ad-hoc
            // signed app); keep the menu bar panel responsive meanwhile.
            password = await Task.detached { passwords.read() ?? "" }.value
            reconnect()
        }
    }

    public func update(_ configuration: Configuration, password: String) {
        if password != self.password { passwords.write(password) }
        self.password = password
        self.configuration = configuration
        if let data = try? JSONEncoder().encode(configuration) {
            store.set(data, forKey: Self.configurationKey)
        }
        device = makeDevice()
        reconnect()
    }

    /// Say goodbye before sleeping so Home Assistant marks the light unavailable right away.
    public func macWillSleep() {
        isAsleep = true
        client?.stop(farewell: device.macAvailability(online: false))
    }

    public func macDidWake() {
        isAsleep = false
        if let client { client.start() } else { reconnect() }
    }

    // MARK: - Publishing

    private func publishState() {
        client?.publish(device.stateMessage(session.settings))
    }

    private func publishMonitorAvailability() {
        client?.publish(device.monitorAvailability(connected: session.isConnected))
    }

    /// Everything Home Assistant needs after it (or we) (re)connect: discovery, availability, state.
    private func announce() {
        guard let client else { return }
        client.subscribe(device.commandTopics)
        device.discoveryMessages().forEach(client.publish)
        client.publish(device.macAvailability(online: true))
        publishMonitorAvailability()
        publishState()
    }

    private func handle(_ message: MQTTMessage) {
        if message.topic == device.homeAssistantStatusTopic {
            if String(decoding: message.payload, as: UTF8.self) == HomeAssistantDevice.onlinePayload { announce() }
            return
        }
        guard
            let settings = device.settings(
                applying: message, to: session.settings, lastLitEffect: session.lastLitEffect
            )
        else { return }
        session.settings = settings
        // Echo right away, even if nothing changed, so Home Assistant's UI settles.
        publishState()
    }

    // MARK: - Connection

    private func reconnect() {
        client?.stop(farewell: device.macAvailability(online: false))
        client = nil
        let c = configuration
        guard c.enabled, !c.host.trimmingCharacters(in: .whitespaces).isEmpty, !isAsleep else {
            status = .off
            return
        }
        let client = makeClient(
            .init(
                host: c.host.trimmingCharacters(in: .whitespaces),
                port: UInt16(clamping: c.port),
                useTLS: c.useTLS,
                username: c.username,
                password: password,
                clientID: "glowbar-\(device.id)",
                will: device.will
            ))
        client.onStateChange = { [weak self] state in self?.clientStateChanged(state) }
        client.onConnect = { [weak self] in self?.announce() }
        client.onMessage = { [weak self] message in self?.handle(message) }
        self.client = client
        client.start()
    }

    private func clientStateChanged(_ state: MQTTClient.State) {
        switch state {
        case .stopped: status = .off
        case .connecting: if case .retrying = status {} else { status = .connecting }
        case .connected: status = .connected
        case let .retrying(reason): status = .retrying(reason)
        }
    }

    // MARK: - Identity

    /// The device for the current configuration, with the ID saved on first use.
    private func makeDevice() -> HomeAssistantDevice {
        let id: String
        if let saved = store.string(forKey: Self.deviceIDKey) {
            id = saved
        } else {
            id = String(UUID().uuidString.replacingOccurrences(of: "-", with: "").prefix(8)).lowercased()
            store.set(id, forKey: Self.deviceIDKey)
        }
        let trimmedPrefix = configuration.discoveryPrefix.trimmingCharacters(in: CharacterSet(charactersIn: "/ "))
        return HomeAssistantDevice(
            id: id,
            name: "Glowbar on \(computerName())",
            discoveryPrefix: trimmedPrefix.isEmpty ? "homeassistant" : trimmedPrefix,
            softwareVersion: softwareVersion
        )
    }
}
