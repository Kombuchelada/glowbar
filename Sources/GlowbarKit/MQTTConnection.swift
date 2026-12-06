import Foundation
import Network

/// What a broker connection reports to `MQTTClient`, always on the main actor.
enum MQTTConnectionEvent: Equatable, Sendable {
    /// The transport is up; the client sends CONNECT next.
    case ready
    case received([UInt8])
    /// The connection can't go on; the client drops it and retries, showing `reason`.
    case failed(reason: String)
}

/// A byte stream to the broker. `MQTTClient` makes a new one for each attempt.
@MainActor
protocol MQTTConnection: AnyObject {
    /// Set by the client before `start()`; cleared when it drops the connection.
    var eventHandler: ((MQTTConnectionEvent) -> Void)? { get set }
    func start()
    /// Calls `completion` once the bytes have been handed to the network.
    func send(_ bytes: [UInt8], completion: (@MainActor () -> Void)?)
    func cancel()
}

/// Reports whether the network is usable. `MQTTClient` makes a new one each time it starts.
@MainActor
protocol NetworkPathMonitor: AnyObject {
    /// Calls `onChange` with the current state, then on every change, until `cancel()`.
    func start(onChange: @escaping @MainActor (_ isSatisfied: Bool) -> Void)
    func cancel()
}

/// A TCP or TLS connection through Network.framework.
final class NWMQTTConnection: MQTTConnection {
    var eventHandler: ((MQTTConnectionEvent) -> Void)?
    private let connection: NWConnection

    init(configuration: MQTTClient.Configuration) {
        let parameters: NWParameters = configuration.useTLS ? .tls : .tcp
        let port = NWEndpoint.Port(rawValue: configuration.port) ?? 1883
        connection = NWConnection(host: NWEndpoint.Host(configuration.host), port: port, using: parameters)
    }

    func start() {
        connection.stateUpdateHandler = { [weak self] newState in
            DispatchQueue.main.async { self?.stateChanged(newState) }
        }
        connection.start(queue: .main)
    }

    func send(_ bytes: [UInt8], completion: (@MainActor () -> Void)?) {
        connection.send(
            content: Data(bytes),
            completion: .contentProcessed { _ in
                DispatchQueue.main.async { completion?() }
            })
    }

    func cancel() {
        connection.cancel()
    }

    private func stateChanged(_ newState: NWConnection.State) {
        switch newState {
        case .ready:
            eventHandler?(.ready)
            receive()
        case let .waiting(error), let .failed(error):
            eventHandler?(.failed(reason: Self.describe(error)))
        case .cancelled:
            eventHandler?(.failed(reason: "Connection closed"))
        default:
            break
        }
    }

    /// Keeps reading until the client lets go of this connection.
    private func receive() {
        connection.receive(minimumIncompleteLength: 1, maximumLength: 64 * 1024) { [weak self] data, _, isComplete, error in
            DispatchQueue.main.async {
                guard let self, self.eventHandler != nil else { return }
                if let data { self.eventHandler?(.received(Array(data))) }
                if let error {
                    self.eventHandler?(.failed(reason: Self.describe(error)))
                } else if isComplete {
                    self.eventHandler?(.failed(reason: "The broker closed the connection"))
                } else if self.eventHandler != nil {
                    self.receive()
                }
            }
        }
    }

    private static func describe(_ error: NWError) -> String {
        switch error {
        case let .posix(code) where code == .ECONNREFUSED: "The broker refused the connection"
        case let .posix(code) where code == .ENETUNREACH || code == .EHOSTUNREACH: "Broker not reachable from this network"
        case let .dns(code): "Can't find the broker's address (DNS error \(code))"
        case let .tls(status): "TLS error \(status)"
        default: error.localizedDescription
        }
    }
}

/// The system's network path, through Network.framework.
final class NWNetworkPathMonitor: NetworkPathMonitor {
    private let monitor = NWPathMonitor()

    init() {}

    func start(onChange: @escaping @MainActor (_ isSatisfied: Bool) -> Void) {
        monitor.pathUpdateHandler = { path in
            let isSatisfied = path.status == .satisfied
            DispatchQueue.main.async { onChange(isSatisfied) }
        }
        monitor.start(queue: .main)
    }

    func cancel() {
        monitor.cancel()
    }
}
