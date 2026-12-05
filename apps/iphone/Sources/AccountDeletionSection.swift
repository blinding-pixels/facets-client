import SwiftUI

struct AccountDeletionSection: View {
    @ObservedObject var session: PhoneSession
    let state: AccountDeletionStateDto
    @State private var confirming = false
    @State private var deleting = false
    @State private var failure: String?
    @State private var billing: String?
    @State private var openingBilling = false

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Delete account").font(Tokens.Typeface.heading)
            if let words = AccountWords.deletionStatus(state.status) {
                Text(words).accessibilityAddTraits(.updatesFrequently)
            }
            if (state.status == .blocked && !state.blockingSpaces.isEmpty) || state.status == .relayRefused {
                Text("Before you can delete your account:").font(Tokens.Typeface.emphasis)
                ForEach(state.blockingSpaces, id: \.spaceId) { space in
                    VStack(alignment: .leading) {
                        Text(space.name.trimmingCharacters(in: .whitespaces).isEmpty ? "Unnamed Space" : space.name).font(Tokens.Typeface.emphasis)
                        Text(space.role == .owner ? "You own this Space." : "You’re a member of this Space. Ask the owner to remove you.")
                    }
                    .accessibilityElement(children: .combine)
                    if space.role == .owner {
                        NavigationLink("Delete Space") { SpaceScreen(session: session, spaceId: space.spaceId) }
                    }
                }
                if state.status == .relayRefused {
                    Text("You own a shared Space that isn’t on this iPhone. A member needs to let you back in before you can delete it.")
                }
            }
            if let failure {
                Text(failure).foregroundStyle(Tokens.Tint.refusal)
            }
            if state.status == .available, let stillBilling = AccountWords.stillBilling(state.stillBilling) {
                Text(stillBilling).font(Tokens.Typeface.emphasis)
                Button(openingBilling ? "Opening billing…" : "Manage billing") { manageBilling() }
                    .disabled(deleting || openingBilling)
                StatusLine(words: billing)
            }
            if state.status == .available {
                Button(deleting ? "Deleting your account…" : "Delete account", role: .destructive) { confirming = true }
                    .disabled(deleting)
            }
        }
        .confirmationDialog("Delete your account?", isPresented: $confirming, titleVisibility: .visible) {
            Button("Delete with Face ID", role: .destructive) { delete(.touchId) }
            Button("Use recovery phrase instead", role: .destructive) { delete(.recoveryPhrase) }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text((AccountWords.stillBilling(state.stillBilling).map { $0 + " " } ?? "") + "Your account and backups are removed from Facets’ servers. All your devices are signed out. Changes that haven’t synced yet won’t sync. Everything on this iPhone stays, read-only, until you start over. This can’t be undone.")
        }
    }

    private func manageBilling() {
        openingBilling = true
        Task {
            billing = await openAccountBilling(session, .manageAll,
                                               opened: "Billing opened in your browser. Cancel there, then come back to delete your account.")
            openingBilling = false
        }
    }

    private func delete(_ confirmWith: AccountDeletionConfirmationDto) {
        deleting = true
        Task {
            failure = await session.deleteAccount(confirmWith: confirmWith)
            deleting = false
        }
    }
}
