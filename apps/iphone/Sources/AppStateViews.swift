import SwiftUI

enum GateState: Equatable {
    case keptVault(reason: String)
    case moveHere
    case grantRevoked

    init?(unsupportedReason reason: String) {
        switch reason {
        case "local-store-keychain-secret-missing", "local-store-keychain-secret-mismatch", "local-store-pair-inconsistent":
            self = .keptVault(reason: reason)
        default: return nil
        }
    }
}

enum VaultAction {
    case moveHere, setAside, startOver, recover
}

struct GateView: View {
    @ObservedObject var session: PhoneSession
    let state: GateState

    var body: some View {
        StateScreen(session: session, title: title, message: message) {
            switch state {
            case let .keptVault(reason):
                Text(AccountWords.unavailable(reason))
                Text("Facets leaves this data exactly as it is. If it came from your other device, move your account here: your recovery phrase opens it and this iPhone takes over. Or set this iPhone up from scratch: Facets moves this data aside, untouched.")
                ActionButton(session: session, title: "Move my account to this iPhone", busyTitle: "Moving your account here…", action: .moveHere, prominent: true)
                ActionButton(session: session, title: "Set up this iPhone from scratch", busyTitle: "Setting up this iPhone…", action: .setAside)
                    .accessibilityIdentifier("start-fresh")
            case .moveHere:
                ActionButton(session: session, title: "Open with recovery phrase", busyTitle: "Opening your data…", action: .recover, prominent: true)
            case .grantRevoked:
                Button("Check access again") { Task { await session.refresh() } }
                    .facetsButton(prominent: true)
            }
        }
    }

    private var title: String {
        switch state {
        case .keptVault: "Your Facets data is safe"
        case .moveHere: "Your Facets data is ready to move here"
        case .grantRevoked: "Space access was revoked"
        }
    }

    private var message: String? {
        switch state {
        case .keptVault: nil
        case .moveHere: "Sign in to Facets in the browser, then enter your recovery phrase. This iPhone becomes the device that opens your Facets data, and your other device stops opening it."
        case .grantRevoked: "Your access to this Space was revoked, so Facets keeps your data closed to its shared features. You can keep working locally on this device, or ask the Space owner to restore access."
        }
    }
}

struct UnavailableView: View {
    @ObservedObject var session: PhoneSession
    let message: String

    var body: some View {
        StateScreen(session: session, title: "Facets is unavailable", message: message) {
            Button("Retry") { Task { await session.reopen() } }
                .facetsButton(prominent: true)
        }
    }
}

struct StateScreen<Actions: View>: View {
    @ObservedObject var session: PhoneSession
    let title: String
    let message: String?
    var onDesk = false
    @ViewBuilder let actions: Actions
    @State private var reporting = false
    @State private var deskTop = 0.0

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                Text(title).font(Tokens.Typeface.screenTitle).accessibilityAddTraits(.isHeader)
                if let message { Text(message) }
                actions
                Button("Report a problem") { reporting = true }
                    .accessibilityIdentifier("report-a-problem")
                    .font(Tokens.Typeface.status)
                    .frame(minHeight: Tokens.Size.minimumHitTarget)
                    .contentShape(Rectangle())
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding()
            .padding(.top, onDesk ? deskTop : 0)
        }
        .onGeometryChange(for: Double.self) { proxy in
            let inset = proxy.safeAreaInsets
            return BlossomDesign.restingBottom(width: proxy.size.width + inset.leading + inset.trailing,
                                               height: proxy.size.height + inset.top + inset.bottom) - inset.top
        } action: { deskTop = $0 }
        .facetsGround(onDesk ? AnyShapeStyle(Color.clear) : AnyShapeStyle(Tokens.Tint.ground))
        .sheet(isPresented: $reporting) {
            NavigationStack {
                FeedbackView(session: session, kind: .problem)
                    .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Close") { reporting = false } } }
            }
            .platformPrompts(session)
        }
    }
}

struct ActionButton: View {
    @ObservedObject var session: PhoneSession
    let title: String
    let busyTitle: String
    let action: VaultAction
    var prominent = false

    var body: some View {
        let button = Button { Task { await session.run(action) } } label: {
            Text(session.runningVault == action ? busyTitle : title).frame(maxWidth: .infinity)
        }
        .disabled(session.runningVault != nil)
        button.facetsButton(prominent: prominent)
        if action == .recover && session.runningVault == .recover {
            Button("Cancel") { Task { await session.cancelRecovery() } }
        }
    }
}

struct RetiredNotice: View {
    @ObservedObject var session: PhoneSession
    @State private var confirming = false

    var body: some View {
        if let words = AccountWords.retired(session.retirement) {
            VStack(alignment: .leading, spacing: 8) {
                Label(words, systemImage: "info.circle")
                    .font(Tokens.Typeface.status)
                    .accessibilityAddTraits(.updatesFrequently)
                if session.phase == .locked {
                    Text("Unlock Facets to start over.").font(Tokens.Typeface.status)
                } else {
                    Button(session.runningVault == .startOver ? "Starting over…" : "Start over on this iPhone") { confirming = true }
                        .disabled(session.runningVault != nil)
                }
            }
            .confirmationDialog("Start over on this iPhone?", isPresented: $confirming, titleVisibility: .visible) {
                Button("Start over", role: .destructive) { Task { await session.startOver() } }
                Button("Cancel", role: .cancel) {}
            } message: {
                Text(AccountWords.startOver)
            }
        }
    }
}
