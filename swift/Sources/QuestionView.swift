import SwiftUI

struct QuestionView: View {
    let form: Question
    let submit: ([(String, String)]) -> Void
    @State private var dates: [Int: Date] = [:]
    @State private var ranges: [Int: Double] = [:]
    @State private var choices: [Int: Set<Int>] = [:]

    private var visible: [Int] { form.visible(choices).sorted() }

    private func answer() {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.calendar = Calendar(identifier: .gregorian)
        formatter.dateFormat = "yyyy-MM-dd"
        var pairs: [(String, String)] = []
        for i in visible {
            let field = form.fields[i]
            let name = "field_\(i)"
            switch field.kind {
            case "date": pairs.append((name, formatter.string(from: dates[i] ?? .now)))
            case "range": pairs.append((name, String(Int(ranges[i] ?? field.midpoint))))
            default:
                for index in (choices[i] ?? []).sorted() {
                    pairs.append((name, field.choices![index]))
                }
            }
        }
        submit(pairs)
    }

    var body: some View {
        GroupBox {
            VStack(alignment: .leading, spacing: 12) {
                ForEach(visible, id: \.self) { i in
                    let field = form.fields[i]
                    if let options = field.choices, field.kind == "multi" {
                        Text(field.label).font(.headline)
                        ForEach(options.indices, id: \.self) { index in
                            Toggle(options[index], isOn: Binding(
                                get: { choices[i]?.contains(index) == true },
                                set: { checked in
                                    if checked { choices[i, default: []].insert(index) }
                                    else { choices[i]?.remove(index) }
                                }
                            ))
                        }
                    } else if field.kind == "date" {
                        DatePicker(field.label, selection: Binding(
                            get: { dates[i] ?? .now }, set: { dates[i] = $0 }
                        ), displayedComponents: .date)
                    } else if let min = field.min, let max = field.max {
                        Text("\(field.label) · \(Int(ranges[i] ?? field.midpoint))")
                        Slider(value: Binding(get: { ranges[i] ?? field.midpoint },
                                              set: { ranges[i] = $0 }),
                               in: Double(min)...Double(max), step: 1)
                            .accessibilityLabel(field.label)
                    }
                }
                Button("Submit", action: answer)
                    .disabled(visible.contains { form.fields[$0].kind == "multi" && choices[$0, default: []].isEmpty })
            }
        } label: { Text(form.title) }
    }
}
