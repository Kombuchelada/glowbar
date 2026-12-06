import Foundation
import Observation

/// Where the session and the Home Assistant bridge keep settings between launches.
/// `UserDefaults` is the app's store.
public protocol SettingsStore: AnyObject {
    func data(forKey key: String) -> Data?
    func string(forKey key: String) -> String?
    func set(_ value: Any?, forKey key: String)
}

extension UserDefaults: SettingsStore {}

/// The saved lighting settings and the controller they're sent to: restored whenever the
/// controller appears, and sent (debounced) whenever they change.
@MainActor
@Observable
public final class LightingSession {
    public enum Status: Equatable {
        case searching
        case connected(String)
        case applied(String)
        case failed(String)
    }

    public var settings: LightingSettings {
        didSet {
            guard settings != oldValue else { return }
            if settings.effect != .off { lastLitEffect = settings.effect }
            save()
            scheduleApply()
        }
    }

    public private(set) var status: Status = .searching
    public private(set) var controllerName: String?
    public private(set) var firmware: String?

    /// The effect to restore when something turns the light back on (Home Assistant's "on").
    @ObservationIgnored public private(set) var lastLitEffect: Effect {
        didSet { store.set(lastLitEffect.rawValue, forKey: Self.lastLitKey) }
    }

    /// Called when a controller appears or disappears.
    @ObservationIgnored public var onConnectionChange: (() -> Void)?
    /// Called once rapid changes have settled and been sent, so state can be published.
    @ObservationIgnored public var onSettingsSettled: (() -> Void)?

    @ObservationIgnored private let source: any LightingControllerSource
    @ObservationIgnored private let store: any SettingsStore
    @ObservationIgnored private let clock: any Clock<Duration>
    @ObservationIgnored private let displayName: @MainActor (any LightingController) -> String
    @ObservationIgnored private var pendingApply: Task<Void, Never>?
    @ObservationIgnored private static let settingsKey = "lightingSettings"
    @ObservationIgnored private static let lastLitKey = "lastLitEffect"

    /// `displayName` names a connected controller; by default, its USB product name.
    public convenience init(
        source: any LightingControllerSource,
        store: any SettingsStore,
        displayName: @escaping @MainActor (any LightingController) -> String = { $0.productName }
    ) {
        self.init(source: source, store: store, clock: ContinuousClock(), displayName: displayName)
    }

    init(
        source: any LightingControllerSource,
        store: any SettingsStore,
        clock: any Clock<Duration>,
        displayName: @escaping @MainActor (any LightingController) -> String = { $0.productName }
    ) {
        self.source = source
        self.store = store
        self.clock = clock
        self.displayName = displayName
        let saved = store.data(forKey: Self.settingsKey)
            .flatMap { try? JSONDecoder().decode(LightingSettings.self, from: $0) }
        let initial = saved ?? LightingSettings()
        lastLitEffect =
            store.string(forKey: Self.lastLitKey).flatMap(Effect.init(rawValue:))
            ?? (initial.effect == .off ? .staticColor : initial.effect)
        settings = initial
    }

    /// Starts watching for controllers.
    public func start() {
        source.onChange = { [weak self] in self?.controllersChanged() }
        source.start()
    }

    public var isConnected: Bool { controllerName != nil }

    /// Re-reads the connected controller's name, for when the display it belongs to appears.
    public func refreshControllerName() {
        guard let controller = source.controllers.first else { return }
        controllerName = displayName(controller)
    }

    public func applyNow() {
        // Without a monitor, settings stay saved and are sent when one connects.
        guard let controller = source.controllers.first else { return }
        do {
            try controller.apply(settings)
            firmware = controller.firmwareVersion
            status = .applied(settings.effect.displayName)
        } catch {
            status = .failed(error.localizedDescription)
        }
    }

    private func controllersChanged() {
        guard let controller = source.controllers.first else {
            controllerName = nil
            firmware = nil
            status = .searching
            onConnectionChange?()
            return
        }
        let name = displayName(controller)
        controllerName = name
        status = .connected(name)
        onConnectionChange?()
        restoreSettings(to: controller)
    }

    /// The controller loses its state whenever the monitor cuts its power, which happens on every
    /// standby wake (about every 30 s while the display sleeps), not just when the cable is
    /// unplugged. It boots showing the factory effect, so send the saved settings every time it
    /// shows up; otherwise a bar set to Off lights up at night. It may not answer in the first
    /// moments after enumerating, so retry briefly.
    private func restoreSettings(to controller: any LightingController, attempt: Int = 0) {
        applyNow()
        guard case .failed = status, attempt < 4 else { return }
        let clock = clock
        Task { [weak self] in
            try? await clock.sleep(for: .milliseconds(250))
            guard let self, source.controllers.first === controller else { return }
            restoreSettings(to: controller, attempt: attempt + 1)
        }
    }

    /// Debounce so dragging a slider or the color wheel doesn't flood the controller.
    private func scheduleApply() {
        pendingApply?.cancel()
        let clock = clock
        pendingApply = Task { [weak self] in
            try? await clock.sleep(for: .milliseconds(150))
            guard !Task.isCancelled else { return }
            self?.applyNow()
            self?.onSettingsSettled?()
        }
    }

    private func save() {
        if let data = try? JSONEncoder().encode(settings) {
            store.set(data, forKey: Self.settingsKey)
        }
    }
}
