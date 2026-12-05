import Foundation
import SwiftUI
import UIKit

struct RecoveryPrompt: Identifiable {
    typealias Answer = [Usize: String]?

    let id = UUID()
    let words: [String]
    let slots: [RecoveryPhraseWordSlotDto]
    let replacesEarlierPhrase: Bool
    let finish: (Answer) -> Void
}

extension RecoveryPhraseWordSlotDto: Decodable {
    private enum Keys: CodingKey { case position, expectedWordLength }

    public init(from decoder: any Decoder) throws {
        let slot = try decoder.container(keyedBy: Keys.self)
        self.init(position: try slot.decode(Usize.self, forKey: .position),
                  expectedWordLength: try slot.decode(Usize.self, forKey: .expectedWordLength))
    }
}

final class PhoneRecoveryPhraseScreen: NativeRecoveryPhraseScreen, @unchecked Sendable {
    private struct Request: Decodable {
        let words: [String]
        let challengeSlots: [RecoveryPhraseWordSlotDto]
        let replacesEarlierPhrase: Bool
    }

    weak var session: PhoneSession?

    func show(requestJson: String) -> UInt64 {
        guard let request = try? JSONDecoder().decode(Request.self, from: Data(requestJson.utf8)) else { return 0 }
        let answered = DispatchSemaphore(value: 0)
        var answer: RecoveryPrompt.Answer = nil
        DispatchQueue.main.async {
            guard let session = self.session else { answered.signal(); return }
            session.present(RecoveryPrompt(
                words: request.words, slots: request.challengeSlots,
                replacesEarlierPhrase: request.replacesEarlierPhrase,
                finish: { answer = $0; answered.signal() }))
        }
        answered.wait()
        let body: [String: Any] = answer.map { words in
            ["status": "confirmed", "words": words.sorted { $0.key < $1.key }.map { ["position": $0.key, "word": $0.value] }]
        } ?? ["status": "dismissed"]
        return nativeResponse((try? JSONSerialization.data(withJSONObject: body)) ?? Data())
    }

    func release(response: UInt64) {
        free(UnsafeMutableRawPointer(bitPattern: UInt(response)))
    }
}

func nativeResponse(_ data: Data) -> UInt64 {
    var data = data
    defer { data.resetBytes(in: 0..<data.count) }
    guard let copy = malloc(data.count + 1)?.assumingMemoryBound(to: UInt8.self) else { return 0 }
    data.copyBytes(to: copy, count: data.count)
    copy[data.count] = 0
    return UInt64(UInt(bitPattern: copy))
}

struct RecoveryPhraseView: View {
    let session: PhoneSession
    let prompt: RecoveryPrompt
    let answer: (RecoveryPrompt.Answer) -> Void
    @State private var confirming = false
    @State private var typed: [Usize: String] = [:]
    @State private var mismatch: Usize?
    @State private var unsaved: String?
    @FocusState private var focused: Usize?

    var body: some View {
        NavigationStack {
            FacetsForm {
                if confirming { confirmSection } else { wordsSection }
            }
            .id(confirming)
            .navigationTitle(confirming ? "Confirm your phrase" : "Your recovery phrase")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { answer(nil) } }
            }
        }
        .interactiveDismissDisabled()
        .platformPrompts(session)
    }

    private func savePDF() async {
        let chosen = await Task.detached { FileHandoff.chooseSaveDestination(suggestedName: "Facets Recovery Phrase.pdf") }.value
        guard let file = chosen.map(URL.init(fileURLWithPath:)) else { return saved(Self.notSaved) }
        let size = await session.read(or: Self.notSaved, onScreen: true) {
            try RecoveryPhrasePDF(words: prompt.words).render().write(to: file)
            return try file.resourceValues(forKeys: [.fileSizeKey]).fileSize ?? 0
        }
        saved((size.value ?? 0) > 0 ? nil : size.words ?? Self.notSaved)
    }

    private static let notSaved = "The recovery phrase PDF wasn't saved. Try again."

    private func saved(_ problem: String?) {
        announce(problem ?? "Recovery phrase PDF saved.")
        unsaved = problem
        if problem == nil { answer(Dictionary(uniqueKeysWithValues: prompt.slots.map { ($0.position, prompt.words[Int($0.position) - 1]) })) }
    }

    private var wordsSection: some View {
        Group {
            Section {
                Text(prompt.replacesEarlierPhrase
                     ? "This new phrase replaces your earlier one, which no longer works. Write these 24 words down in order and keep them somewhere safe."
                     : "Write these 24 words down in order and keep them somewhere safe. If you lose this phrase, we cannot help you recover your data.")
            }
            Section("Words") {
                ForEach(Array(prompt.words.enumerated()), id: \.offset) { index, word in
                    LabeledContent("\(index + 1).", value: word)
                        .accessibilityElement(children: .ignore)
                        .accessibilityLabel("Word \(index + 1) of \(prompt.words.count): \(word)")
                }
            }
            Section {
                Button("Save the PDF and continue — Keep it digital") { Task { await savePDF() } }
                    .accessibilityHint("Opens a save dialog to save your 24 recovery phrase words as a PDF and finish this step.")
                Button("I'm analog, I'll write these words down and enter them on the next screen") { confirming = true }
                if let unsaved { Text(unsaved).foregroundStyle(Tokens.Tint.refusal) }
            }
        }
    }

    private var confirmSection: some View {
        Group {
            Section {
                Text("Type the words you wrote down to confirm you have them.")
            }
            Section {
                ForEach(Array(prompt.slots.enumerated()), id: \.element) { index, slot in
                    let next = prompt.slots.dropFirst(index + 1).first?.position
                    TextField("Word \(slot.position)", text: binding(for: slot.position))
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                        .focused($focused, equals: slot.position)
                        .submitLabel(next == nil ? .done : .next)
                        .onSubmit { focused = next }
                        .accessibilityLabel("Word \(slot.position) of \(prompt.words.count)")
                }
                if let mismatch {
                    Text("Word \(mismatch) doesn't match. Check what you wrote down and try again.")
                        .foregroundStyle(Tokens.Tint.refusal)
                        .accessibilityAddTraits(.updatesFrequently)
                }
            }
            Section {
                Button("Confirm") { submit() }
                Button("Show the words again") { confirming = false }
            }
        }
    }

    private func binding(for position: Usize) -> Binding<String> {
        Binding(get: { typed[position, default: ""] }, set: { typed[position] = $0; mismatch = nil })
    }

    private func submit() {
        let answers = Dictionary(uniqueKeysWithValues: prompt.slots.map {
            ($0.position, typed[$0.position, default: ""].trimmingCharacters(in: .whitespaces).lowercased())
        })
        mismatch = prompt.slots.map(\.position).first { answers[$0] != prompt.words[Int($0) - 1] }
        if mismatch == nil { answer(answers) }
    }
}

struct RecoveryPhrasePDF {
    let words: [String]

    func render() -> Data {
        let page = CGRect(x: 0, y: 0, width: 612, height: 792)
        return UIGraphicsPDFRenderer(bounds: page).pdfData { context in
            context.beginPage()
            var y: CGFloat = 72
            func draw(_ text: String, _ font: UIFont) {
                let string = NSAttributedString(string: text, attributes: [.font: font])
                string.draw(in: CGRect(x: 72, y: y, width: page.width - 144, height: 200))
                y += string.boundingRect(with: CGSize(width: page.width - 144, height: 200),
                                         options: .usesLineFragmentOrigin, context: nil).height + 16
            }
            draw("Facets recovery phrase", .boldSystemFont(ofSize: 24))
            draw("Anyone with this document can access your vault. Store it securely.", .systemFont(ofSize: 13))
            let columnWidth = (page.width - 144) / 3
            for (index, word) in words.enumerated() {
                NSAttributedString(string: "\(index + 1). \(word)", attributes: [.font: UIFont.systemFont(ofSize: 16)])
                    .draw(at: CGPoint(x: 72 + CGFloat(index % 3) * columnWidth, y: y + CGFloat(index / 3) * 32))
            }
        }
    }
}
