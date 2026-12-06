@testable import GlowbarKit
import Foundation
import Testing

private let purplePulse = LightingSettings(effect: .pulse, color: RGB(red: 0x80, green: 0x00, blue: 0xFF), speed: 5)

@MainActor
private func makeSession(
    store: InMemorySettingsStore = InMemorySettingsStore(), clock: TestClock = TestClock()
) -> (LightingSession, FakeControllerSource) {
    let source = FakeControllerSource()
    let session = LightingSession(source: source, store: store, clock: clock)
    session.start()
    return (session, source)
}

@MainActor @Test func savedSettingsAreSentWheneverTheControllerAppears() async {
    let clock = TestClock()
    let (session, source) = makeSession(clock: clock)
    session.settings = purplePulse
    await clock.advance(by: .seconds(1))

    let first = FakeController()
    source.plug(first)
    #expect(first.applied == [purplePulse])

    // The monitor cuts the controller's power on every standby wake; it comes back as a new device.
    source.unplug()
    let second = FakeController()
    source.plug(second)
    #expect(second.applied == [purplePulse])
    #expect(session.status == .applied("Pulse"))
}

@MainActor @Test(arguments: [(failures: 2, attempts: 3), (failures: 10, attempts: 5)])
func restoreRetriesEvery250msUpTo4Times(failures: Int, attempts: Int) async {
    let clock = TestClock()
    let (session, source) = makeSession(clock: clock)
    let controller = FakeController()
    controller.failuresLeft = failures
    source.plug(controller)
    #expect(controller.attempts == 1)

    await clock.advance(by: .milliseconds(249))
    #expect(controller.attempts == 1)
    await clock.advance(by: .milliseconds(1))
    #expect(controller.attempts == 2)

    await clock.advance(by: .seconds(5))
    #expect(controller.attempts == attempts)
    let succeeded = failures < attempts
    #expect(controller.applied == (succeeded ? [LightingSettings()] : []))
    if case .failed = session.status { #expect(!succeeded) } else { #expect(succeeded) }
}

@MainActor @Test func restoreStopsRetryingWhenTheControllerChanges() async {
    let clock = TestClock()
    let (session, source) = makeSession(clock: clock)
    let stale = FakeController()
    stale.failuresLeft = .max
    source.plug(stale)

    let replacement = FakeController()
    source.plug(replacement)
    await clock.advance(by: .seconds(5))

    #expect(stale.attempts == 1)
    #expect(replacement.applied == [LightingSettings()])
    #expect(session.status == .applied("Static"))
}

@MainActor @Test func rapidChangesSendOneApplyWithTheLatestSettingsThenSettle() async {
    let clock = TestClock()
    let (session, source) = makeSession(clock: clock)
    let controller = FakeController()
    source.plug(controller)
    var appliedWhenSettled: [Int] = []
    session.onSettingsSettled = { appliedWhenSettled.append(controller.applied.count) }

    session.settings.effect = .meteor
    await clock.advance(by: .milliseconds(100))
    session.settings.color = RGB(red: 0, green: 0x80, blue: 0xFF)
    await clock.advance(by: .milliseconds(100))
    session.settings.speed = 6
    await clock.advance(by: .milliseconds(149))
    #expect(controller.applied == [LightingSettings()])

    await clock.advance(by: .milliseconds(1))
    let latest = LightingSettings(effect: .meteor, color: RGB(red: 0, green: 0x80, blue: 0xFF), speed: 6)
    #expect(controller.applied == [LightingSettings(), latest])
    #expect(appliedWhenSettled == [2])
}

@MainActor @Test func settingsPersistAndTheLastLitEffectIsRemembered() {
    // Saved by an earlier version of the app under the same keys.
    let store = InMemorySettingsStore()
    store.values["lightingSettings"] = Data(#"{"effect":"off","color":{"red":0,"green":128,"blue":255},"speed":5,"brightness":7}"#.utf8)
    store.values["lastLitEffect"] = "meteor"
    let saved = LightingSettings(effect: .off, color: RGB(red: 0, green: 0x80, blue: 0xFF), speed: 5, brightness: 7)

    let (session, _) = makeSession(store: store)
    #expect(session.settings == saved)
    #expect(session.lastLitEffect == .meteor)

    session.settings.effect = .pulse
    session.settings.effect = .off
    session.settings.brightness = 3

    let (reloaded, _) = makeSession(store: store)
    var changed = saved
    changed.brightness = 3
    #expect(reloaded.settings == changed)
    #expect(reloaded.lastLitEffect == .pulse)
}
