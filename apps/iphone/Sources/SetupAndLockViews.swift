import SwiftUI

struct SetupView: View {
    @ObservedObject var session: PhoneSession
    let step: SetupStep

    var body: some View {
        NavigationStack {
            FacetsForm { content }
                .navigationTitle(title)
                .disabled(session.busy)
        }
    }

    private var title: String {
        switch step {
        case .welcome: "Welcome to Facets"
        case .profile: "What's your name?"
        case .unlockKey: "Use Face ID"
        case .recoveryPhrase: "Recovery phrase"
        case .finish: "You're set up"
        case .firstRun(.notifications): "Notifications"
        case .firstRun(.firstSpace): "Name your first Space"
        }
    }

    @ViewBuilder private var content: some View {
        switch step {
        case .welcome:
            Section {
                Button(session.busy ? "Linking this iPhone…" : "Link to a phone or Mac you already use") {
                    Task { await session.linkThisDevice() }
                }
                .facetsRowButton()
                .disabled(session.busy || session.runningVault != nil)
                .accessibilityHint("Signs in, then scans the code your Mac shows.")
                ActionButton(session: session, title: "Use my recovery phrase", busyTitle: "Opening your account…", action: .recover)
                    .accessibilityHint("For when you no longer have your other device. Signs in, then asks for your 24 words.")
                Button("Start fresh on this iPhone") { session.startFresh() }
                    .disabled(session.busy || session.runningVault != nil)
            }
        case .profile:
            Section {
                TextField("First name", text: session.typed("setup-first-name")).textContentType(.givenName)
                TextField("Last name", text: session.typed("setup-last-name")).textContentType(.familyName)
                TextField("Email", text: session.typed("setup-email"))
                    .textContentType(.emailAddress).keyboardType(.emailAddress).textInputAutocapitalization(.never)
            } footer: {
                Text("Email is optional.")
            }
            Section {
                let first = session.typed("setup-first-name").wrappedValue
                Button("Continue") {
                    Task {
                        await session.beginSetup(firstName: first, lastName: session.typed("setup-last-name").wrappedValue,
                                                 email: session.typed("setup-email").wrappedValue)
                    }
                }
                .disabled(first.trimmingCharacters(in: .whitespaces).isEmpty)
            }
        case .unlockKey:
            Section {
                Text("Facets opens with Face ID or your iPhone passcode. The key stays on this iPhone, so a copy of your data can't be opened anywhere else.")
                Button("Turn on Face ID") { Task { await session.createUnlockKey() } }
            }
        case .recoveryPhrase:
            Section {
                Text("Facets uses a recovery phrase in case you ever lose your devices. It will be shown on the next screen. Please note that if you lose this phrase, we cannot help you recover your data.")
                Button("Show recovery phrase") { Task { await session.showRecoveryPhrase() } }
            }
        case .finish:
            Section {
                Text("Your data stays on this iPhone. You can turn on sync later.")
                Button("Continue") { Task { await session.finishSetup() } }
            }
        case .firstRun(.notifications):
            Section {
                Text("Keep track of your events, reminders and deadlines in Facets.")
                Button("Turn on notifications") { Task { await session.turnOnNotifications() } }
                    .facetsRowButton()
            } footer: {
                Text("No marketing or 'please open this app' notifications. Pinky promise.")
            }
            Section {
                Button("Not now") { Task { await session.finishFirstRun(.notifications) } }
            }
        case .firstRun(.firstSpace):
            Section {
                TextField("Space name", text: session.typed("first-space-name"))
            } footer: {
                Text("You can keep this Space personal or choose to add more people to this Space.")
            }
            Section {
                let name = session.typed("first-space-name").wrappedValue.trimmingCharacters(in: .whitespacesAndNewlines)
                Button("Create Space") { Task { await session.createFirstSpace(named: name) } }
                    .facetsRowButton()
                Button("Skip") { Task { await session.finishFirstRun(.firstSpace) } }
            }
        }
    }
}

struct LockedView: View {
    @ObservedObject var session: PhoneSession

    private var recoveryAvailable: Bool {
        session.lockedRecoveryAvailable && session.backend?.localStore.state != .open
    }

    var body: some View {
        StateScreen(
            session: session,
            title: "Facets is locked",
            message: nil,
            onDesk: true
        ) {
            Button { Task { await session.unlock() } } label: {
                Text(session.busy ? "Unlocking Facets…" : "Unlock Facets").frame(maxWidth: .infinity)
            }
            .facetsButton(prominent: true)
            .accessibilityHint("Uses Face ID.")
            .disabled(session.busy || session.runningVault != nil)
            if recoveryAvailable {
                ActionButton(session: session, title: "Use recovery phrase", busyTitle: "Restoring…", action: .recover)
            }
            if session.backend?.localStore.state == .open, let work = session.backend?.sync.unsentWork,
               let line = AccountWords.stillSyncing(work) {
                Text(line).font(Tokens.Typeface.status).foregroundStyle(Tokens.Tint.secondary)
            }
            RetiredNotice(session: session)
        }
    }
}

struct LockSettingsView: View {
    @ObservedObject var session: PhoneSession

    var body: some View {
        FacetsForm {
            if let settings = session.deviceSettings {
                Picker("Require Face ID", selection: Binding(get: { settings.lockAfter },
                                                             set: { value in Task { await session.saveDeviceSettings(lockAfter: value) } })) {
                    ForEach(DeviceLockAfterDto.choices, id: \.self) { Text($0.label).tag($0) }
                }
                .pickerStyle(.inline)
            }
            Section {
                Text("When you leave Facets, it stays open for this long. Locking your iPhone always locks Facets.")
            }
        }
        .inlineTitle("Lock")
    }
}
