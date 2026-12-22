import Charts
import SwiftUI

enum Goal: Decodable, Equatable, Sendable {
    case atLeast(Double)
    case atMost(Double)

    private enum Key: String, CodingKey {
        case atLeast = "at_least", atMost = "at_most"
    }

    init(from decoder: Decoder) throws {
        let box = try decoder.container(keyedBy: Key.self)
        if let value = try box.decodeIfPresent(Double.self, forKey: .atLeast) { self = .atLeast(value) }
        else { self = .atMost(try box.decode(Double.self, forKey: .atMost)) }
    }

    func status(_ current: Double, format: (String) -> String = { $0 }) -> (met: Bool, text: String) {
        let (met, sign, value) = switch self {
        case .atLeast(let value): (current >= value, "≥", value)
        case .atMost(let value): (current <= value, "≤", value)
        }
        let target = value == value.rounded() && abs(value) < 1e15 ? String(format: "%.0f", value) : "\(value)"
        return (met, "\(met ? "On" : "Off") target · \(sign) \(format(target))")
    }
}

/// Same rules as `metric_display` in src/layout.rs. The delta is always computed here.
struct Metric: Equatable {
    let values: [Double]
    let comparison: String

    init?(_ report: Report, format: CellFormat = { _, text in text }) {
        guard report.kind == "metric", (1...2).contains(report.columns.count) else { return nil }
        values = report.rows.compactMap { $0.last.flatMap(Double.init) }.filter(\.isFinite)
        guard !values.isEmpty, values.count == report.rows.count else { return nil }
        guard values.count > 1 else { comparison = ""; return }
        let previous = values[values.count - 2]
        let change = values[values.count - 1] - previous
        var text = ""
        if change.isFinite {
            if change != 0, abs(change) < 0.005 {
                text = String(format: "%+.2e", change)
            } else {
                text = String(format: "%+.2f", change)
                while text.hasSuffix("0") { text.removeLast() }
                if text.hasSuffix(".") { text.removeLast() }
            }
        }
        let percent = change / abs(previous) * 100
        if percent.isFinite { text += String(format: " (%+.1f%%)", percent) }
        comparison = text + " vs " + report.formatted(report.rows[report.rows.count - 2], format).joined(separator: " · ")
    }
}

struct MetricView: View {
    let report: Report
    let metric: Metric
    let format: CellFormat

    var body: some View {
        let field = report.columns.last!
        let latest = report.formatted(report.rows.last!, format)
        let status = report.goal?.status(metric.values.last!) { format(field, $0) }
        let color: Color = status.map { $0.met ? .green : .red } ?? .primary
        let label = (field.lowercased() == report.title.lowercased() ? [] : [field])
            + latest.dropLast()
        HStack {
            VStack(alignment: .leading) {
                if !label.isEmpty { Text(label.joined(separator: " · ")).font(.caption).foregroundStyle(.secondary) }
                Text(latest.last!).font(.largeTitle.bold()).foregroundStyle(color)
            }
            if metric.values.count > 1 {
                // Scale first, so opposite extremes cannot overflow the axis.
                let scale = metric.values.reduce(1) { max($0, abs($1)) }
                Chart(metric.values.indices, id: \.self) { i in
                    LineMark(x: .value("Index", i), y: .value(field, metric.values[i] / scale))
                }
                .foregroundStyle(color)
                .chartXAxis(.hidden).chartYAxis(.hidden)
                .chartYScale(domain: .automatic(includesZero: false))
                .frame(height: 50)
                .accessibilityElement().accessibilityLabel("\(field) trend")
            }
        }.monospacedDigit()
        if !metric.comparison.isEmpty { Text(metric.comparison).font(.caption).monospacedDigit() }
        if let status { Text(status.text).font(.caption.bold()).foregroundStyle(color) }
    }
}
