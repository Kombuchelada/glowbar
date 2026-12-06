@testable import GlowbarKit
import Foundation

/// A controller that records what it's asked to show and fails while `failuresLeft` is above zero.
final class FakeController: LightingController {
    let productName: String
    var firmwareVersion: String? = "1.0"
    var failuresLeft = 0
    private(set) var applied: [LightingSettings] = []
    private(set) var attempts = 0

    init(productName: String = "Fake Monitor") { self.productName = productName }

    func apply(_ settings: LightingSettings) throws {
        attempts += 1
        guard failuresLeft == 0 else {
            failuresLeft -= 1
            throw LightingError.badReply
        }
        applied.append(settings)
    }
}

/// Stands in for the hot-plug browser: tests plug and unplug controllers by hand.
@MainActor
final class FakeControllerSource: LightingControllerSource {
    private(set) var controllers: [any LightingController] = []
    var onChange: (() -> Void)?

    func start() {}

    func plug(_ controller: FakeController) {
        controllers = [controller]
        onChange?()
    }

    func unplug() {
        controllers = []
        onChange?()
    }
}

/// Keeps saved values in memory so tests leave nothing in the user's defaults.
final class InMemorySettingsStore: SettingsStore {
    var values: [String: Any] = [:]

    func data(forKey key: String) -> Data? { values[key] as? Data }
    func string(forKey key: String) -> String? { values[key] as? String }
    func set(_ value: Any?, forKey key: String) { values[key] = value }
}
