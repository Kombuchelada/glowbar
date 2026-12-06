@testable import GlowbarKit
import Foundation
import Testing

// Drives MQTTClient through fake connections and a fake network monitor on a TestClock:
// no sockets, no broker, no real waiting.

/// One connection the client opened. The test plays the broker by feeding it events.
@MainActor
private final class FakeConnection: MQTTConnection {
    var eventHandler: ((MQTTConnectionEvent) -> Void)?
    private(set) var sent: [[UInt8]] = []
    private(set) var isCancelled = false

    func start() {}
    func send(_ bytes: [UInt8], completion: (@MainActor () -> Void)?) {
        sent.append(bytes)
        completion?()
    }
    func cancel() { isCancelled = true }

    func becomeReady() { eventHandler?(.ready) }
    func reply(_ bytes: [UInt8]) { eventHandler?(.received(bytes)) }
    func fail() { eventHandler?(.failed(reason: "Connection lost")) }
}

@MainActor
private final class FakePathMonitor: NetworkPathMonitor {
    private var handler: ((Bool) -> Void)?

    func start(onChange: @escaping @MainActor (Bool) -> Void) { handler = onChange }
    func cancel() { handler = nil }

    func report(satisfied: Bool) { handler?(satisfied) }
}

@MainActor
private final class Harness {
    let clock = TestClock()
    let network = FakePathMonitor()
    private(set) var connections: [FakeConnection] = []
    private(set) var client: MQTTClient!

    var latest: FakeConnection { connections[connections.count - 1] }

    init(keepAlive: UInt16 = 30) {
        let network = network
        client = MQTTClient(
            configuration: .init(host: "broker.test", port: 1883, clientID: "c", keepAlive: keepAlive),
            connectionFactory: { [unowned self] _ in
                let connection = FakeConnection()
                connections.append(connection)
                return connection
            },
            pathMonitorFactory: { network },
            clock: clock
        )
    }

    /// Completes the handshake on the latest connection with CONNACK `code`.
    func connAck(_ code: UInt8) {
        latest.becomeReady()
        latest.reply(MQTTPacket.packet(MQTTPacket.typeConnAck << 4, [0, code]))
    }
}

private let pingResp = MQTTPacket.packet(MQTTPacket.typePingResp << 4, [])

@MainActor @Test func backoffDoublesToAMinuteAndResetsOnConnAck() async {
    let harness = Harness()
    harness.client.start()

    let expectedDelays: [Int] = [2, 4, 8, 16, 32, 60, 60]
    for seconds in expectedDelays {
        let attempts = harness.connections.count
        harness.latest.fail()
        await harness.clock.advance(by: .seconds(seconds) - .milliseconds(1))
        #expect(harness.connections.count == attempts, "retried before \(seconds) s")
        await harness.clock.advance(by: .milliseconds(1))
        #expect(harness.connections.count == attempts + 1, "didn't retry after \(seconds) s")
    }

    harness.connAck(0)
    #expect(harness.client.state == .connected)
    harness.latest.fail()
    await harness.clock.advance(by: .seconds(2))
    #expect(harness.connections.count == expectedDelays.count + 2)
}

@MainActor @Test func networkReturningWhileRetryingReconnectsAtOnce() async {
    let harness = Harness()
    harness.client.start()
    harness.network.report(satisfied: true)
    harness.latest.fail()
    await harness.clock.advance(by: .seconds(2))
    harness.latest.fail()  // next retry would be in 4 s

    harness.network.report(satisfied: false)
    #expect(harness.connections.count == 2)
    harness.network.report(satisfied: true)
    #expect(harness.connections.count == 3)

    // Backoff starts over too.
    harness.latest.fail()
    await harness.clock.advance(by: .seconds(2))
    #expect(harness.connections.count == 4)
}

@MainActor @Test func unansweredPingRetries() async {
    let harness = Harness(keepAlive: 30)  // pings every 20 s
    harness.client.start()
    harness.connAck(0)

    await harness.clock.advance(by: .seconds(20))
    #expect(harness.latest.sent.last == MQTTPacket.pingReq)
    harness.latest.reply(pingResp)

    await harness.clock.advance(by: .seconds(20))
    #expect(harness.client.state == .connected)
    #expect(harness.latest.sent.filter { $0 == MQTTPacket.pingReq }.count == 2)

    await harness.clock.advance(by: .seconds(20))
    #expect(harness.client.state == .retrying(reason: "The broker stopped responding"))
    #expect(harness.latest.isCancelled)
}

@MainActor @Test(arguments: [
    (UInt8(1), "The broker doesn't support MQTT 3.1.1"),
    (2, "The broker rejected the client ID"),
    (3, "The broker is unavailable"),
    (4, "The broker rejected the username or password"),
    (5, "The broker rejected the username or password"),
    (6, "The broker refused the connection (code 6)"),
])
func connAckRefusalBecomesReason(code: UInt8, reason: String) {
    let harness = Harness()
    harness.client.start()
    harness.connAck(code)
    #expect(harness.client.state == .retrying(reason: reason))
}
