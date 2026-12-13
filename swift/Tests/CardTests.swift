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
    #expect(fixtures.count == 7)
    for card in fixtures {
        let view = CardView(card, onReply: { _ in }, onSubmit: { _ in }).frame(width: 350)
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

@Test func williEnvelope() throws {
    let json = #"{"card":"layout","layout":{"view":{"kind":"table","title":"Inbox","columns":["Name"],"rows":[["Home"]]}}}"#
    let card = try JSONDecoder().decode(Card.self, from: Data(json.utf8))
    guard case .view(let report) = card.content else { Issue.record("Expected a table"); return }
    #expect(report.rows == [["Home"]])
}
