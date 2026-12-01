import SwiftUI

struct SyncLinkSection: View {
    @ObservedObject var session: PhoneSession
    let status: AccountBootstrapStatusDto?
    @Environment(\.times) private var times
    @State private var challenge: SyncLinkChallengeDto?
    @State private var message: String?
    @State private var linking = false

    private var linkState: AccountLinkStateDto { status?.accountLink.state ?? .notLinked }
    private var accountLink: Bool {
        switch linkState {
        case .notLinked, .linked: false
        case .linkUnavailable, .restoreRelinkRequired: true
        }
    }
    private var syncOn: Bool { linkState == .linked && session.today.sync?.servicePhase == .online }
    private var setupUnfinished: Bool { status?.onboardingComplete != true || status?.bindingStatement == nil }

    private var title: String {
        if linking { return "Opening your browser…" }
        if accountLink { return "Link account" }
        if syncOn { return "Sync on" }
        return linkState == .linked ? "Link account again" : "Turn on sync"
    }

    private var hint: String {
        if setupUnfinished {
            return accountLink ? "Finish setting up Facets before linking your account." : "Finish setting up Facets before turning on sync."
        }
        if challenge != nil { return "Approve the link in your browser." }
        if syncOn { return "Sync is on." }
        if linkState == .linked { return "Opens the Facets website so you can link this iPhone to your account again." }
        return accountLink ? "Opens the Facets website so you can link this iPhone to your account."
                           : "Opens the Facets website so you can turn on sync for this iPhone."
    }

    var body: some View {
        Button(title) { Task { await link() } }
            .disabled(setupUnfinished || syncOn || linking || challenge != nil)
            .onDisappear { challenge = nil }
            .onChange(of: session.signInClosings) {
                guard challenge != nil else { return }
                challenge = nil
                message = accountLink ? "Linking was cancelled. Nothing changed." : "Turning on sync was cancelled. Nothing changed."
            }
            .task(id: session.revision) { await observe() }
        Text(hint).font(Tokens.Typeface.status).foregroundStyle(Tokens.Tint.secondary)
        if let challenge {
            Text("Link code \(challenge.shortCode). Expires \(times.words(challenge.expiresAt, .clock)). Keep Facets open until linking finishes.")
        }
        if let message {
            Text(message).accessibilityAddTraits(.updatesFrequently)
        }
    }

    private func link() async {
        linking = true
        message = nil
        let opened = await session.openSyncLink()
        linking = false
        guard let opened, opened.status == .ready, let challenge = opened.challenge else {
            return message = AccountWords.syncLink(opened?.unavailableReason)
        }
        self.challenge = challenge
        message = accountLink ? "Finish linking in your browser." : "Finish turning on sync in your browser."
    }

    private func observe() async {
        guard let challenge, let outcome = await session.pollSyncLink(challenge.linkChallengeId),
              self.challenge?.linkChallengeId == challenge.linkChallengeId else { return }
        switch outcome.status {
        case .pending:
            return
        case .completed:
            message = accountLink ? "Account linked." : "Sync turned on."
        case .unavailable:
            message = AccountWords.syncLink(outcome.unavailableReason)
        }
        self.challenge = nil
        await session.loadToday()
    }
}
