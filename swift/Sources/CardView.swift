import Charts
import SwiftUI

/// Read-only by default. Only the host can supply a reply or validated form destination.
public struct CardView: View {
    private let card: Card
    private let reply: ((String) -> Void)?
    private let submit: (([(String, String)]) -> Void)?

    public init(_ card: Card, onReply: ((String) -> Void)? = nil,
                onSubmit: (([(String, String)]) -> Void)? = nil) {
        self.card = card
        reply = onReply
        submit = onSubmit
    }

    public var body: some View {
        switch card.content {
        case .decision(let question):
            GroupBox {
                ForEach(question.choices, id: \.self) { choice in
                    if let reply {
                        Button(choice) { reply(choice) }.buttonStyle(.bordered)
                    } else { Text(choice) }
                }
            } label: { Text(question.title) }
        case .form(let form):
            if let submit { QuestionView(form: form, submit: submit).id(form) }
            else { Text(form.title) }
        case .list(let list):
            GroupBox {
                VStack(alignment: .leading, spacing: 8) {
                    ForEach(list.notes ?? [], id: \.self) { Text($0).font(.caption) }
                    ForEach(list.groups.indices, id: \.self) { group in
                        let section = list.groups[group]
                        if let day = section.day { Text(day).font(.headline) }
                        ForEach(section.items.indices, id: \.self) { i in
                            let item = section.items[i]
                            Divider()
                            HStack(alignment: .top) {
                                VStack {
                                    if let time = item.time { Text(time) }
                                    if let end = item.until { Text(end).font(.caption) }
                                }.monospacedDigit()
                                VStack(alignment: .leading) {
                                    Text(item.title).bold(item.strong == true)
                                        .strikethrough(item.status == "cancelled")
                                    if let detail = item.detail { Text(detail).foregroundStyle(.secondary) }
                                    if let badge = item.badge { Text(badge.text).font(.caption.bold()) }
                                    if item.status == "cancelled" { Text("Cancelled").font(.caption) }
                                    if item.status == "changed" { Text("Changed").font(.caption) }
                                }
                            }.accessibilityElement(children: .combine)
                        }
                    }
                }.frame(maxWidth: .infinity, alignment: .leading)
            } label: { Text(list.title) }
        default: LayoutView(node: card.content)
        }
    }
}

private struct LayoutView: View {
    let node: Card.Content
    var body: some View {
        switch node {
        case .view(let report): ReportView(report: report)
        case .group(let kind, let title, let children):
            let parts = ForEach(children.indices, id: \.self) { LayoutView(node: children[$0]) }
            if let title {
                GroupBox { VStack { parts } } label: { Text(title) }
            } else if kind == "stack" {
                VStack { parts }
            } else if kind == "row" {
                ViewThatFits(in: .horizontal) {
                    HStack(alignment: .top) { parts }
                    VStack { parts }
                }
            } else {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 160))], alignment: .leading) { parts }
            }
        default: EmptyView()
        }
    }
}

private struct ReportView: View {
    let report: Report
    @State private var filter = ""
    @State private var column: Int?
    @State private var descending = false
    @State private var point: Int?

    private var rows: [[String]] {
        let matches = report.rows.filter { row in
            filter.isEmpty || row.contains { $0.localizedCaseInsensitiveContains(filter) }
        }
        guard let column, report.columns.indices.contains(column) else { return matches }
        return matches.sorted { a, b in
            let order = a[column].localizedStandardCompare(b[column])
            return descending ? order == .orderedDescending : order == .orderedAscending
        }
    }

    private var table: some View {
        VStack {
            TextField("Filter rows", text: $filter).textFieldStyle(.roundedBorder)
            ScrollView(.horizontal) {
                Grid(alignment: .leading, horizontalSpacing: 18, verticalSpacing: 8) {
                    GridRow {
                        ForEach(report.columns.indices, id: \.self) { i in
                            Button {
                                if column != i { column = i; descending = false }
                                else if !descending { descending = true }
                                else { column = nil }
                            } label: {
                                Text(report.columns[i] + (column != i ? "" : descending ? " ↓" : " ↑"))
                            }
                        }
                    }
                    ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                        GridRow {
                            ForEach(row.indices, id: \.self) { i in Text(row[i]) }
                        }
                    }
                }.monospacedDigit()
            }
        }
    }

    var body: some View {
        GroupBox {
            VStack(alignment: .leading) {
                if let metric = Metric(report) {
                    MetricView(report: report, metric: metric)
                } else if report.kind == "figures" && report.rows.count == 1 {
                    ForEach(report.columns.indices, id: \.self) { i in
                        Text(report.rows[0][i]).font(.title2.bold())
                        Text(report.columns[i]).font(.caption)
                    }
                } else if report.kind == "compare" {
                    ScrollView(.horizontal) {
                        Grid(alignment: .leading) {
                            ForEach(report.columns.indices, id: \.self) { i in
                                GridRow {
                                    Text(report.columns[i]).bold()
                                    ForEach(report.rows.indices, id: \.self) { j in Text(report.rows[j][i]) }
                                }
                            }
                        }
                    }
                } else if ["line", "bar"].contains(report.kind), report.columns.count == 2,
                          report.rows.allSatisfy({ Double($0[1])?.isFinite == true }) {
                    Text(report.columns[1]).font(.caption)
                    Chart(report.rows.indices, id: \.self) { i in
                        let row = report.rows[i]
                        let x = PlottableValue.value("Index", i)
                        let y = PlottableValue.value(report.columns[1], Double(row[1])!)
                        if report.kind == "line" {
                            LineMark(x: x, y: y).symbol(.circle).accessibilityLabel(row[0])
                        } else {
                            BarMark(x: x, y: y).accessibilityLabel(row[0])
                        }
                    }
                    .chartXAxis {
                        AxisMarks { value in
                            if let i = value.as(Int.self), report.rows.indices.contains(i) {
                                AxisValueLabel { Text(report.rows[i][0]) }
                            }
                        }
                    }
                    .chartXSelection(value: $point).frame(height: 180)
                    if let point, report.rows.indices.contains(point) {
                        Text(report.rows[point].joined(separator: ": ")).monospacedDigit()
                    }
                } else { table }
                if let more = report.more, more > 0 { Text("\(more) more not shown").font(.caption) }
            }.frame(maxWidth: .infinity, alignment: .leading)
        } label: { Text(report.title) }
        .onChange(of: report) { filter = ""; column = nil; point = nil }
    }
}
