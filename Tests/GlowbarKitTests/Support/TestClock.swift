import Foundation

/// A clock that only moves when a test calls `advance(by:)`, so timing logic runs without
/// real waits. Sleepers whose deadline has passed resume in deadline order; cancelling a
/// sleeping task ends its sleep with `CancellationError`, like `ContinuousClock`.
final class TestClock: Clock, @unchecked Sendable {
    struct Instant: InstantProtocol {
        var offset: Duration

        func advanced(by duration: Duration) -> Instant { Instant(offset: offset + duration) }
        func duration(to other: Instant) -> Duration { other.offset - offset }
        static func < (lhs: Instant, rhs: Instant) -> Bool { lhs.offset < rhs.offset }
    }

    private struct Sleeper {
        let deadline: Instant
        let continuation: CheckedContinuation<Void, any Error>
    }

    private let lock = NSLock()
    private var current = Instant(offset: .zero)
    private var sleepers: [UUID: Sleeper] = [:]

    var now: Instant { lock.withLock { current } }
    var minimumResolution: Duration { .zero }

    /// How many tasks are currently sleeping on this clock.
    var sleeperCount: Int { lock.withLock { sleepers.count } }

    func sleep(until deadline: Instant, tolerance: Duration? = nil) async throws {
        let id = UUID()
        try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { continuation in
                let resumeNow: Bool = lock.withLock {
                    if Task.isCancelled || deadline <= current { return true }
                    sleepers[id] = Sleeper(deadline: deadline, continuation: continuation)
                    return false
                }
                if resumeNow {
                    if Task.isCancelled {
                        continuation.resume(throwing: CancellationError())
                    } else {
                        continuation.resume()
                    }
                }
            }
        } onCancel: {
            let sleeper = lock.withLock { sleepers.removeValue(forKey: id) }
            sleeper?.continuation.resume(throwing: CancellationError())
        }
    }

    /// Moves time forward, waking each sleeper whose deadline is reached and letting it run
    /// before waking the next, so work scheduled by a woken task sees the right time.
    func advance(by duration: Duration, isolation: isolated (any Actor)? = #isolation) async {
        let target = lock.withLock { current.advanced(by: duration) }
        await settle()
        while true {
            let next: Sleeper? = lock.withLock {
                guard let (id, sleeper) = sleepers
                    .filter({ $0.value.deadline <= target })
                    .min(by: { $0.value.deadline < $1.value.deadline })
                else {
                    current = target
                    return nil
                }
                sleepers.removeValue(forKey: id)
                current = max(current, sleeper.deadline)
                return sleeper
            }
            guard let next else { break }
            next.continuation.resume()
            await settle()
        }
        await settle()
    }

    /// Gives tasks that are ready to run (including main-actor work) a chance to finish.
    /// Yields on the caller's actor: yielding from the global pool would race the caller's
    /// actor instead of queueing behind its pending work.
    func settle(isolation: isolated (any Actor)? = #isolation) async {
        for _ in 0..<50 { await Task.yield() }
    }
}
