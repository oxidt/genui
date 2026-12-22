import Foundation

/// Decode only resolved server snapshots. Never interpret model syntax on the device.
public struct Card: Decodable, Equatable, Sendable {
    enum Content: Decodable, Equatable, Sendable {
        case view(Report)
        case group(String, String?, [Content])
        case list(Items)
        case decision(Decision)
        case form(Question)

        enum Key: String, CodingKey {
            case view, layout, row, grid, stack, card, title, children, block, decision, form
        }

        init(from decoder: Decoder) throws {
            guard decoder.codingPath.count <= 18 else { throw invalid(decoder) }
            let box = try decoder.container(keyedBy: Key.self)
            let tag = try? box.decode(String.self, forKey: .card)
            if let tag {
                // App-tagged chat envelopes carry view and list properties inline.
                switch tag {
                case "layout": self = try Self.layout(box)
                case "view": self = .view(try Report(from: decoder))
                case "decision": self = .decision(try Decision(from: decoder))
                case "list": self = .list(try Items(from: decoder))
                case "form": self = .form(try Question(from: decoder))
                default: throw invalid(decoder)
                }
                return
            }
            guard box.allKeys.count == 1, let key = box.allKeys.first else { throw invalid(decoder) }
            switch key {
            case .view: self = .view(try box.decode(Report.self, forKey: key))
            case .layout: self = try Self.layout(box)
            case .row, .stack, .grid:
                self = .group(key.rawValue, nil, try box.decode([Content].self, forKey: key))
            case .card:
                let group = try box.nestedContainer(keyedBy: Key.self, forKey: key)
                self = .group("card", try group.decode(String.self, forKey: .title),
                              try group.decode([Content].self, forKey: .children))
            case .block: self = .list(try box.decode(Items.self, forKey: key))
            case .decision: self = .decision(try box.decode(Decision.self, forKey: key))
            case .form: self = .form(try box.decode(Question.self, forKey: key))
            default: throw invalid(decoder)
            }
        }

        private static func layout(_ box: KeyedDecodingContainer<Key>) throws -> Content {
            let child = try box.decode(Content.self, forKey: .layout)
            switch child {
            case .view, .group: return child
            default: throw DecodingError.dataCorruptedError(forKey: .layout, in: box, debugDescription: "Expected layout")
            }
        }

        func valid(depth: Int, remaining: inout Int) -> Bool {
            remaining -= 1
            guard depth <= 6, remaining >= 0 else { return false }
            switch self {
            case .group(_, _, let children):
                return !children.isEmpty && children.allSatisfy { $0.valid(depth: depth + 1, remaining: &remaining) }
            case .view(let data):
                return (1...6).contains(data.columns.count) && (1...50).contains(data.rows.count)
                    && data.rows.allSatisfy { $0.count == data.columns.count }
            case .decision(let question):
                return depth == 1 && plain(question.title, 160) && validChoices(question.choices, 4)
            case .list: return depth == 1
            case .form(let form): return depth == 1 && form.valid
            }
        }
    }

    let content: Content

    public init(from decoder: Decoder) throws {
        content = try Content(from: decoder)
        var remaining = 32
        guard content.valid(depth: 1, remaining: &remaining) else { throw invalid(decoder) }
    }
}

private func invalid(_ decoder: Decoder) -> DecodingError {
    .dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "Invalid GenUI card"))
}

struct Report: Decodable, Equatable, Sendable {
    let kind, title: String
    let columns: [String]
    let rows: [[String]]
    let more: Int?
    let goal: Goal?

    func formatted(_ row: [String], _ format: CellFormat) -> [String] {
        zip(columns, row).map(format)
    }
}

struct Decision: Decodable, Equatable, Sendable {
    let title: String
    let choices: [String]
}

struct Items: Decodable, Equatable, Sendable {
    struct Group: Decodable, Equatable, Sendable {
        struct Item: Decodable, Equatable, Sendable {
            struct Badge: Decodable, Equatable, Sendable {
                let text, tone: String
            }
            let title: String
            let time, until, detail, status: String?
            let strong: Bool?
            let badge: Badge?
        }
        let day: String?
        let items: [Item]
    }
    let title: String
    let notes: [String]?
    let groups: [Group]
}

private func plain(_ text: String, _ maximum: Int) -> Bool {
    !text.isEmpty && text.unicodeScalars.count <= maximum
        && text.split(whereSeparator: { $0.isWhitespace }).joined(separator: " ") == text
        && !text.unicodeScalars.contains {
            switch $0.value {
            case 0...31, 127...159, 0x200B...0x200F, 0x202A...0x202E, 0x2060...0x206F, 0xFEFF: true
            default: false
            }
        }
}

private func validChoices(_ choices: [String], _ maximum: Int) -> Bool {
    (2...maximum).contains(choices.count) && Set(choices).count == choices.count
        && choices.allSatisfy { plain($0, 60) && !$0.hasPrefix("/") }
}

struct Question: Decodable, Hashable, Sendable {
    struct Field: Decodable, Hashable, Sendable {
        let kind, label: String
        let min, max: Int32?
        let choices: [String]?
        var midpoint: Double { ceil((Double(min ?? 0) + Double(max ?? 0)) / 2) }
    }
    struct Condition: Decodable, Hashable, Sendable {
        let field, source, choice: Int
    }
    let title: String
    let fields: [Field]
    let conditions: [Condition]?

    var valid: Bool {
        guard plain(title, 160), (1...6).contains(fields.count),
              Set(fields.map(\.label)).count == fields.count,
              fields.allSatisfy({ plain($0.label, 80) }) else { return false }
        let rules = conditions ?? []
        guard Set(rules.map(\.field)).count == rules.count, rules.allSatisfy({ rule in
            fields.indices.contains(rule.field) && (0..<rule.field).contains(rule.source)
                && fields[rule.source].kind == "multi"
                && fields[rule.source].choices?.indices.contains(rule.choice) == true
        }) else { return false }
        return fields.allSatisfy { field in
            switch field.kind {
            case "date": return true
            case "multi": return validChoices(field.choices ?? [], 12)
            case "range": return (field.min ?? .max) < (field.max ?? .min)
            default: return false
            }
        }
    }

    func visible(_ selections: [Int: Set<Int>]) -> Set<Int> {
        var visible = Set<Int>()
        for i in fields.indices {
            if let rule = conditions?.first(where: { $0.field == i }),
               !visible.contains(rule.source) || selections[rule.source]?.contains(rule.choice) != true {
                continue
            }
            visible.insert(i)
        }
        return visible
    }
}
