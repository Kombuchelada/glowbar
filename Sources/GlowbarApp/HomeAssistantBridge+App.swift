import GlowbarKit
import AppKit
import Security
import SystemConfiguration

extension HomeAssistantBridge {
    /// The app's bridge: configuration in the user's defaults, the password in the keychain,
    /// and the Mac announced offline while it sleeps.
    static func forApp(session: LightingSession) -> HomeAssistantBridge {
        let bridge = HomeAssistantBridge(
            session: session,
            store: UserDefaults.standard,
            passwords: KeychainBrokerPassword(),
            computerName: { (SCDynamicStoreCopyComputerName(nil, nil) as String?) ?? "Mac" },
            softwareVersion: Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String
        )
        let center = NSWorkspace.shared.notificationCenter
        center.addObserver(forName: NSWorkspace.willSleepNotification, object: nil, queue: .main) { [weak bridge] _ in
            MainActor.assumeIsolated { bridge?.macWillSleep() }
        }
        center.addObserver(forName: NSWorkspace.didWakeNotification, object: nil, queue: .main) { [weak bridge] _ in
            MainActor.assumeIsolated { bridge?.macDidWake() }
        }
        return bridge
    }
}

/// The broker password, kept in the login keychain.
private struct KeychainBrokerPassword: BrokerPasswordStore {
    private var query: [String: Any] {
        [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: "io.github.kombuchelada.glowbar.mqtt",
            kSecAttrAccount as String: "broker",
        ]
    }

    func read() -> String? {
        var item: CFTypeRef?
        var search = query
        search[kSecReturnData as String] = true
        guard SecItemCopyMatching(search as CFDictionary, &item) == errSecSuccess, let data = item as? Data else { return nil }
        return String(decoding: data, as: UTF8.self)
    }

    func write(_ password: String) {
        SecItemDelete(query as CFDictionary)
        guard !password.isEmpty else { return }
        var item = query
        item[kSecValueData as String] = Data(password.utf8)
        item[kSecAttrLabel as String] = "Glowbar MQTT broker"
        SecItemAdd(item as CFDictionary, nil)
    }
}
