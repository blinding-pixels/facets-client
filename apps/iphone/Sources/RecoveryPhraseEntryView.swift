import SwiftUI

struct PhraseEntryPrompt: Identifiable {
    enum Purpose: String, Decodable {
        case accountRecovery = "account-recovery"
        case backupSave = "backup-save"
        case backupRestore = "backup-restore"
        case accountDeletion = "account-deletion"
    }

    let id = UUID()
    let purpose: Purpose
    let finish: ([String]?) -> Void
}

extension PhoneRecoveryPhraseScreen {
    func enter(requestJson: String) -> UInt64 {
        struct Request: Decodable { let purpose: PhraseEntryPrompt.Purpose }
        guard let request = try? JSONDecoder().decode(Request.self, from: Data(requestJson.utf8)) else { return 0 }
        let answered = DispatchSemaphore(value: 0)
        var words: [String]?
        DispatchQueue.main.async {
            guard let session = self.session else { answered.signal(); return }
            session.present(PhraseEntryPrompt(purpose: request.purpose) { words = $0; answered.signal() })
        }
        answered.wait()
        let body: [String: Any] = words.map { words in
            ["status": "entered", "words": words.enumerated().map { ["position": $0.offset + 1, "word": $0.element] }]
        } ?? ["status": "dismissed"]
        words = nil
        return nativeResponse((try? JSONSerialization.data(withJSONObject: body)) ?? Data())
    }
}

let recoveryPhraseWordCount = 24

struct RecoveryPhraseEntryView: View {
    let prompt: PhraseEntryPrompt
    let answer: ([String]?) -> Void
    @State private var words = Array(repeating: "", count: recoveryPhraseWordCount)
    @FocusState private var focused: Int?

    private var explanation: String {
        switch prompt.purpose {
        case .accountRecovery: "Enter the 24 words of your recovery phrase, in order, to open your Facets data on this iPhone."
        case .backupSave: "Enter your 24 recovery words. They lock the encrypted copy so only you can restore it."
        case .backupRestore: "Enter the 24 recovery words of the account that made this backup."
        case .accountDeletion: "Enter your 24 recovery words to confirm you want to delete your account."
        }
    }

    var body: some View {
        NavigationStack {
            FacetsForm {
                Section { Text(explanation) }
                Section("Recovery phrase") {
                    ForEach(0..<recoveryPhraseWordCount, id: \.self) { index in
                        TextField("Word \(index + 1)", text: $words[index])
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                            .textContentType(.oneTimeCode)
                            .focused($focused, equals: index)
                            .submitLabel(index == recoveryPhraseWordCount - 1 ? .done : .next)
                            .onSubmit { focused = index == recoveryPhraseWordCount - 1 ? nil : index + 1 }
                            .onChange(of: words[index]) { _, typed in spread(typed, from: index) }
                            .accessibilityLabel("Word \(index + 1) of \(recoveryPhraseWordCount)")
                    }
                }
                Section {
                    Button("Continue") { answer(words.map { $0.trimmingCharacters(in: .whitespaces).lowercased() }) }
                        .disabled(words.contains { $0.trimmingCharacters(in: .whitespaces).isEmpty })
                }
            }
            .navigationTitle("Recovery phrase")
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { answer(nil) } } }
            .onAppear { focused = 0 }
        }
        .interactiveDismissDisabled()
    }

    private func spread(_ typed: String, from index: Int) {
        let parts = typed.split(whereSeparator: \.isWhitespace).map(String.init)
        guard parts.count > 1 else { return }
        for (offset, part) in parts.prefix(recoveryPhraseWordCount - index).enumerated() { words[index + offset] = part }
        focused = min(index + parts.count, recoveryPhraseWordCount - 1)
    }
}
