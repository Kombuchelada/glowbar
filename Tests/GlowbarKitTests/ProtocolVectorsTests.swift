import Foundation
import Testing

@testable import GlowbarKit

// docs/protocol-vectors.txt holds the reports this encoder builds, and the Linux tool's tests
// (linux/tests/protocol_vectors.rs) check its encoder against the same file, so the two can't
// drift apart. After changing a report on purpose, run scripts/protocol-vectors.sh and make
// linux/src/protocol.rs match.

private func hex(_ bytes: [UInt8]) -> String {
    bytes.map { String(format: "%02x", $0) }.joined()
}

private func vectorLines() throws -> [[String]] {
    let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    let text = try String(contentsOf: root.appendingPathComponent("docs/protocol-vectors.txt"), encoding: .utf8)
    return text.split(separator: "\n").filter { !$0.hasPrefix("#") }.map { $0.split(separator: " ").map(String.init) }
}

@Test func encoderBuildsTheSharedVectors() throws {
    var effectsSeen = Set<Effect>()
    for fields in try vectorLines() {
        let label = fields.dropLast().joined(separator: " ")
        let built: [UInt8]
        switch (fields[0], fields.count) {
        case ("control", 3):
            let controls: [String: [UInt8]] = [
                "queryInfo": ReportBuilder.queryInfo(),
                "reset": ReportBuilder.foSeriesReset(),
                "apply": ReportBuilder.apply(),
                "disableStripStreaming": ReportBuilder.disableStripStreaming(),
            ]
            built = try #require(controls[fields[1]], "no control report named \(fields[1])")
        case ("effect", 6):
            let effect = try #require(Effect(rawValue: fields[1]), "no effect named \(fields[1])")
            let speed = try #require(Int(fields[2]), "\(label)")
            let brightness = try #require(Int(fields[3]), "\(label)")
            let color = try #require(RGB(hex: fields[4]), "\(label)")
            effectsSeen.insert(effect)
            built = ReportBuilder.effect(LightingSettings(effect: effect, color: color, speed: speed, brightness: brightness))
        default:
            Issue.record("a vector line this test doesn't understand: \(label)")
            continue
        }
        #expect(hex(built) == fields[fields.count - 1], "\(label)")
    }
    #expect(effectsSeen == Set(Effect.allCases))
}
