import SwiftUI

@MainActor
final class WordComparison: ObservableObject {
    static let shared = WordComparison()

    struct Prompt: Identifiable {
        let id = UUID()
        let peerDisplayName: String
        let words: [String]
        let checksumWord: String
        let expiresAtUnixMs: UInt64
        let answer: (Bool) -> Void
    }

    @Published var prompt: Prompt?

    nonisolated static func compare(_ request: NativeWordComparison) -> Bool {
        let answered = DispatchSemaphore(value: 0)
        var confirmed = false
        let prompt = Prompt(peerDisplayName: request.peerDisplayName, words: request.words, checksumWord: request.checksumWord,
                            expiresAtUnixMs: request.expiresAtUnixMs) { confirmed = $0; answered.signal() }
        DispatchQueue.main.async { shared.prompt = prompt }
        answered.wait()
        return confirmed
    }

    func answer(_ confirmed: Bool) {
        let prompt = prompt
        self.prompt = nil
        prompt?.answer(confirmed)
    }
}

struct WordComparisonView: View {
    let prompt: WordComparison.Prompt
    let answer: (Bool) -> Void
    @Environment(\.times) private var times

    var body: some View {
        NavigationStack {
            FacetsList {
                Section {
                    Text("Compare these words with the other member.")
                }
                Section {
                    ForEach(Array(prompt.words.enumerated()), id: \.offset) { index, word in
                        LabeledContent("Verification word \(index + 1)", value: word).font(Tokens.Typeface.code(.title3))
                    }
                    LabeledContent("Checksum word", value: prompt.checksumWord).font(Tokens.Typeface.code(.title3))
                }
                Section {
                    Text("Expires \(times.words(Instant.date(ms: prompt.expiresAtUnixMs), .clock))")
                }
            }
            .navigationTitle("Verifying with \(prompt.peerDisplayName)")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Dismiss") { answer(false) } }
                ToolbarItem(placement: .confirmationAction) { Button("Words match") { answer(true) } }
            }
        }
        .interactiveDismissDisabled()
    }
}

struct WordCheck: Identifiable {
    let id: String
    let member: SpacesReadModelMemberDto
    let expiresAtUnixMs: UInt64?

    func expiry(_ times: Times) -> String {
        guard let expiresAtUnixMs else { return "Verification in progress" }
        return "Expires at \(times.words(Instant.date(ms: expiresAtUnixMs), .clock))"
    }

    @MainActor
    static func begin(_ session: PhoneSession, spaceId: String, member: SpacesReadModelMemberDto) async -> (WordCheck?, String?) {
        guard let response = await session.beginWordCheck(spaceId: spaceId, memberId: member.memberId) else {
            return (nil, "Couldn't check this member's words. Try again.")
        }
        switch response.flow?.state {
        case .dismissed?:
            return (nil, "Word check cancelled.")
        case .started?:
            guard let sessionId = response.flow?.sessionId else { return (nil, words(nil)) }
            return (WordCheck(id: sessionId, member: member, expiresAtUnixMs: response.flow?.expiresAtUnixMs), "Words compared for \(member.name).")
        case .failed?, nil:
            return (nil, words(response.flow?.unavailableReason))
        }
    }

    static func words(_ reason: ManualVerificationUnavailableReasonDto?) -> String {
        switch reason {
        case .localStoreNotOpen?: "Unlock Facets to check this member's words."
        case .storeUnavailable?: "Facets couldn't read this member's word check on this iPhone."
        case .staleAuthority?: "This Space just changed. Facets is catching up."
        case .invalid?: "This member couldn't be checked. Choose another member."
        case .sessionExpired?, .sessionMissing?, .sessionConsumed?: "This word check ended. Start a new check."
        case .userPresenceUnavailable?: "This word check needs Face ID or your passcode. Try again when you can confirm."
        case .peerUnavailable?: "This member isn't ready for a word check yet."
        case .trustPinQuarantined?: "Word checks are paused for this member."
        case .unlockKeyBindingMismatch?, .platformUnlockProofMismatch?: "This iPhone's unlock key doesn't match your data. Use your recovery phrase."
        case .nativeWindowUnavailable?, .nativeInputInvalid?: "The word check couldn't be opened."
        case .nativeWindowUnsupported?: "Word checks aren't available on this device."
        case .nativeWindowTimeout?: "The word check closed before it finished. Start a new check."
        case .nativeOutputInvalid?: "The word check couldn't be confirmed."
        case .unavailable?: "This member's words couldn't be checked."
        case nil: "Couldn't check this member's words. Try again."
        }
    }
}

struct WordCheckPanel: View {
    @ObservedObject var session: PhoneSession
    let check: WordCheck
    let done: (String?) -> Void
    let restart: () -> Void
    @State private var confirming = false
    @State private var status: String?
    @Environment(\.times) private var times

    var body: some View {
        NavigationStack {
            FacetsList {
                Section {
                    Text("Words compared. Confirm to mark \(check.member.name) as verified.")
                    StatusLine(words: status ?? check.expiry(times))
                }
                Section {
                    Button(confirming ? "Confirming" : "Confirm") { Task { await confirm() } }
                    Button("Restart") { restart() }
                }
                .disabled(confirming)
            }
            .navigationTitle("Verify \(check.member.name)")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { done(nil) }.disabled(confirming) }
            }
        }
    }

    private func confirm() async {
        confirming = true
        defer { confirming = false }
        guard let response = await session.confirmWordCheck(check.id) else { return }
        guard response.command.status == .applied else {
            return status = "Couldn't check this member's words. Try again."
        }
        done("Manual verification recorded for \(check.member.name).")
    }
}
