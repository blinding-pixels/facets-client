import SwiftUI

struct FeedbackView: View {
    @ObservedObject var session: PhoneSession
    let kind: FeedbackKindDto
    @State private var clientMutationId = UUID().uuidString.lowercased()
    @State private var sending = false
    @State private var result: FeedbackSendResultDto?
    @State private var showingLog = false
    @State private var preview: Result<ProblemReportBundleDto, Unavailable>?

    private var problem: Bool { kind == .problem }
    private var text: Binding<String> { session.typed("feedback-\(kind)") }
    private var trimmed: String { text.wrappedValue.trimmingCharacters(in: .whitespacesAndNewlines) }
    private var sent: Bool { if case .sent? = result { true } else { false } }

    var body: some View {
        FacetsForm {
            if sent {
                Text(problem ? "Your report was sent. Thank you for helping us fix it."
                             : "Your feedback was sent. Thank you for helping shape Facets.")
            } else {
                Section(problem ? "Name the problem in your own words" : "Feedback in your own words") {
                    TextEditor(text: text)
                        .frame(minHeight: 120)
                        .disabled(sending)
                        .onChange(of: text.wrappedValue) { _, typed in
                            text.wrappedValue = String(typed.prefix(problem ? 4096 : 5000))
                            clientMutationId = UUID().uuidString.lowercased()
                            preview = nil
                        }
                        .accessibilityLabel(problem ? "Name the problem in your own words" : "Feedback in your own words")
                }
                if problem {
                    Section {
                        Text("By sending this report you're sending Facets a log of activity in the app. It doesn't include your content or any private or sensitive information, only how the app is working, and we use it only to fix your problem. It isn't shared with anyone outside the Facets team.")
                            .font(Tokens.Typeface.status)
                        DisclosureGroup("Show what will be sent", isExpanded: $showingLog) { log }
                            .onChange(of: showingLog) { _, open in if open { Task { await prepare() } } }
                    }
                }
                if let words {
                    Section { Text(words).foregroundStyle(Tokens.Tint.refusal).accessibilityAddTraits(.updatesFrequently) }
                }
                Section {
                    Button(sending ? "Sending…" : result == nil ? "Send" : "Try again") { Task { await send() } }
                        .disabled(trimmed.isEmpty || sending)
                }
            }
        }
        .scrollDismissesKeyboard(.immediately)
        .inlineTitle(problem ? "Report a problem" : "Product feedback")
        .interactiveDismissDisabled(sending)
        .accessibilityAnnouncement(sent ? "Sent." : words ?? "")
    }

    private var words: String? {
        switch result {
        case .offline?: "Sending feedback needs the internet. Your words are still here, so you can send them once you're online."
        case .tooLarge?: "This report is too large to send. Your words are still here."
        case .rejected?: "Facets couldn't accept this report. Your words are still here. Try again in a minute."
        case .unavailable?: "We couldn't send this yet. Your words are still here. Try again."
        case .sent?, nil: nil
        }
    }

    @ViewBuilder private var log: some View {
        if trimmed.isEmpty {
            Text("Name the problem to see its activity log.")
        } else {
            switch preview {
            case .failure?:
                Text("We couldn't prepare the activity log. Your words are still here.")
                Button("Try preview again") { Task { await prepare() } }
            case let .success(bundle)?:
                Text(bundle.previewLines.isEmpty ? "No activity has been recorded yet." : bundle.previewLines.joined(separator: "\n"))
                    .font(Tokens.Typeface.code(.caption))
                    .textSelection(.enabled)
                    .accessibilityHint("The activity log that will be sent")
                    .accessibilityIdentifier("activity-log")
            case nil:
                EmptyView()
            }
        }
    }

    @discardableResult private func prepare() async -> ProblemReportBundleDto? {
        if case let .success(bundle)? = preview { return bundle }
        preview = await session.prepareProblemReport(title: trimmed)
        guard case let .success(bundle)? = preview else { return nil }
        return bundle
    }

    private func send() async {
        sending = true
        defer { sending = false }
        var bundle: ProblemReportBundleDto?
        if problem {
            bundle = await prepare()
            if bundle == nil { return result = .unavailable }
        }
        result = await session.sendFeedback(kind: kind, text: trimmed, clientMutationId: clientMutationId, bundle: bundle?.bundleBytes)
        if sent { text.wrappedValue = "" }
    }
}
