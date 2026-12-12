import Foundation
import MergeRustCore

/// Duration-based matching with a tolerance in seconds. Implemented in Rust.
public struct DurationMatcher: Sendable {
    /// Default tolerance in seconds (±5 seconds)
    public static let defaultToleranceSeconds: Int = 5

    private let toleranceSeconds: Int

    public init(toleranceSeconds: Int = DurationMatcher.defaultToleranceSeconds) {
        self.toleranceSeconds = toleranceSeconds
    }

    public func matchesWithinTolerance(duration1: Int?, duration2: Int?) -> Bool {
        coreDurationMatches(d1: duration1.map { Int64($0) }, d2: duration2.map { Int64($0) }, tolerance: Int64(toleranceSeconds))
    }

    /// 1.0 for equal, linear decay within tolerance, 0.0 outside, 0.5 when a duration is missing
    public func durationScore(duration1: Int?, duration2: Int?) -> Double {
        coreDurationScore(d1: duration1.map { Int64($0) }, d2: duration2.map { Int64($0) }, tolerance: Int64(toleranceSeconds))
    }

    public func durationDifference(duration1: Int?, duration2: Int?) -> Int? {
        coreDurationDifference(d1: duration1.map { Int64($0) }, d2: duration2.map { Int64($0) }).map { Int($0) }
    }

    public func isAcceptableDifference(duration1: Int?, duration2: Int?, strictMode: Bool = false) -> Bool {
        coreDurationAcceptable(d1: duration1.map { Int64($0) }, d2: duration2.map { Int64($0) }, tolerance: Int64(toleranceSeconds), strictMode: strictMode)
    }
}
