import SwiftUI
import Testing
@testable import OxidtGenUI

private func cards() throws -> [Card] {
    let path = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        .deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("tests/fixtures/cards.json")
    return try JSONDecoder().decode([Card].self, from: Data(contentsOf: path))
}

@Test @MainActor func nativeRendering() throws {
    let fixtures = try cards()
    #expect(fixtures.count == 8)
    for card in fixtures {
        let view = CardView(card, formatCell: { "\($0) \($1)" }, onReply: { _ in }, onSubmit: { _ in }).frame(width: 350)
        #if os(macOS)
        let size = NSHostingView(rootView: view).fittingSize
        #else
        let host = UIHostingController(rootView: view)
        let size = host.sizeThatFits(in: CGSize(width: 350, height: CGFloat.greatestFiniteMagnitude))
        #endif
        #expect(size.width == 350 && size.height > 24)
    }
}

@Test func followUpVisibility() throws {
    let last = try #require(try cards().last)
    guard case .form(let form) = last.content else { Issue.record("Expected a form"); return }
    #expect(form.visible([0: [1]]) == [0, 2])
    #expect(form.visible([0: [0]]) == [0, 1, 2])
    #expect(form.fields[2].midpoint == 8)
}

@Test func rejectsMalformedCards() throws {
    for text in [
        #"{"view":{"kind":"bar","title":"Bad","columns":["A","B"],"rows":[["X"]]}}"#,
        #"{"decision":{"title":"Bad","choices":["/clear","No"]}}"#,
        #"{"form":{"title":"Bad","fields":[{"kind":"secret","label":"Password"}]}}"#,
        #"{"decision":{"title":"Bad","choices":[" /clear","No"]}}"#,
        #"{"form":{"title":"Bad","fields":[{"kind":"multi","label":"Test","choices":["A","A"]}]}}"#,
        #"{"layout":{"decision":{"title":"Bad","choices":["A","B"]}}}"#,
        #"{"row":[{"decision":{"title":"Bad","choices":["A","B"]}}]}"#
    ] {
        #expect(throws: DecodingError.self) { try JSONDecoder().decode(Card.self, from: Data(text.utf8)) }
    }
}

private func report(_ rows: String, goal: String = "null") throws -> Report {
    let json = #"{"kind":"metric","title":"Visits","columns":["Day","Hits"],"rows":\#(rows),"goal":\#(goal)}"#
    return try JSONDecoder().decode(Report.self, from: Data(json.utf8))
}

@Test func metricsMatchTheWebRenderers() throws {
    let metric = try #require(Metric(try report(#"[["Mon","8"],["Tue","12"]]"#)))
    #expect(metric.comparison == "+4 (+50.0%) vs Mon · 8")
    #expect(Metric(try report(#"[["Mon","0"],["Tue","0.25"]]"#))?.comparison == "+0.25 vs Mon · 0")
    #expect(Metric(try report(#"[["Mon","-4"],["Tue","-4"]]"#))?.comparison == "+0 (+0.0%) vs Mon · -4")
    #expect(Metric(try report(#"[["Mon","8"]]"#))?.comparison == "")
    #expect(Metric(try report(#"[["Mon","8"],["Tue","many"]]"#)) == nil)
}

@Test func formattingKnowsTheColumn() throws {
    let euros = { (column: String, text: String) in column == "Hits" ? "€\(text)" : text.uppercased() }
    let visits = try report(#"[["Mon","8"],["Tue","12"]]"#, goal: #"{"at_least":10}"#)
    #expect(visits.formatted(visits.rows[1], euros) == ["TUE", "€12"])
    #expect(Metric(visits, format: euros)?.comparison == "+4 (+50.0%) vs MON · €8")
    #expect(visits.goal?.status(12) { euros("Hits", $0) }.text == "On target · ≥ €10")
}

@Test func metricTargetsIncludeTheBoundary() throws {
    let least = try #require(try report(#"[["Mon","8"]]"#, goal: #"{"at_least":10}"#).goal)
    #expect(least.status(10).met && least.status(10).text == "On target · ≥ 10")
    #expect(!least.status(9.9).met)
    let most = try #require(try report(#"[["Mon","8"]]"#, goal: #"{"at_most":2.5}"#).goal)
    #expect(most.status(2.5).met && most.status(3).text == "Off target · ≤ 2.5")
    #expect(throws: DecodingError.self) { try report(#"[["Mon","8"]]"#, goal: #"{"about":3}"#) }
}

@Test func williEnvelope() throws {
    let json = #"{"card":"layout","layout":{"view":{"kind":"table","title":"Inbox","columns":["Name"],"rows":[["Home"]]}}}"#
    let card = try JSONDecoder().decode(Card.self, from: Data(json.utf8))
    guard case .view(let report) = card.content else { Issue.record("Expected a table"); return }
    #expect(report.rows == [["Home"]])
}
