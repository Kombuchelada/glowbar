import GlowbarKit
import AppKit
import Observation

/// The app's view of the lighting session, plus the Home Assistant bridge that mirrors it.
@MainActor
@Observable
final class AppModel {
    var settings: LightingSettings {
        get { session.settings }
        set { session.settings = newValue }
    }

    var status: LightingSession.Status { session.status }
    var controllerName: String? { session.controllerName }
    var firmware: String? { session.firmware }
    var isConnected: Bool { session.isConnected }
    /// The effect to restore when something turns the light back on (Home Assistant's "on").
    var lastLitEffect: Effect { session.lastLitEffect }

    @ObservationIgnored let homeAssistant = HomeAssistantBridge()
    @ObservationIgnored private let session = LightingSession(
        source: LightingControllerBrowser(),
        store: UserDefaults.standard,
        displayName: { AppModel.monitorDisplayName ?? $0.productName }
    )

    init() {
        session.onConnectionChange = { [weak self] in self?.homeAssistant.publishMonitorAvailability() }
        session.onSettingsSettled = { [weak self] in self?.homeAssistant.publishState() }
        session.start()
        // Over USB-C the controller can enumerate before the display does; rename once it appears.
        NotificationCenter.default.addObserver(
            forName: NSApplication.didChangeScreenParametersNotification, object: nil, queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.session.refreshControllerName() }
        }
        homeAssistant.model = self
        homeAssistant.start()
    }

    func applyNow() { session.applyNow() }

    /// The controller's USB name is generic ("ITE Device"); prefer the display's own name.
    private static var monitorDisplayName: String? {
        NSScreen.screens.map(\.localizedName).first { $0.localizedCaseInsensitiveContains("AORUS") }
    }
}
