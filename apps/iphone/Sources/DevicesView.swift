import SwiftUI

struct DevicesView: View {
    @ObservedObject var session: PhoneSession
    @State private var confirming: AccountDeviceDto?
    @State private var busy: String?
    @State private var message: String?

    private var listed: AccountDevicesDto? { session.held(.devices) }
    private var accountLinked: Bool {
        (session.held(.accountStatus) as AccountBootstrapStatusDto?)?.accountLink.state == .linked
    }

    var body: some View {
        FacetsList {
            if let listed, !listed.available {
                Text("Your devices can't be shown on this device right now.")
            } else if let listed {
                if listed.devices.count <= 1 {
                    Text("Link this iPhone to your Mac to use your account on both.")
                }
                ForEach(listed.devices, id: \.deviceId) { device in
                    VStack(alignment: .leading, spacing: 4) {
                        Text(label(device, in: listed.devices) + (device.thisDevice ? " (this iPhone)" : ""))
                        if device.handingOver && !device.thisDevice {
                            Text("Hasn't finished handing over. It may have edits it never sent. Open Facets on it while it's connected to the internet and it finishes by itself.")
                                .font(Tokens.Typeface.status).foregroundStyle(Tokens.Tint.secondary)
                        }
                        if !device.thisDevice {
                            Button(busy == device.deviceId ? "Removing…" : device.handingOver ? "Finish without it" : "Remove", role: .destructive) {
                                confirming = device
                            }
                            .disabled(busy != nil)
                            .accessibilityLabel(device.handingOver ? "Finish without \(label(device, in: listed.devices))" : "Remove \(label(device, in: listed.devices))")
                        }
                    }
                }
                if listed.overDeviceLimit && !accountLinked {
                    Text("Turn on sync in Account to connect this iPhone and check your device-linking add-on.")
                        .font(Tokens.Typeface.emphasis)
                } else {
                    if listed.overDeviceLimit {
                        Text("You're over your device limit. Remove a device, or buy device linking again. Sync is paused until then, and your changes wait on this device.")
                            .font(Tokens.Typeface.emphasis)
                    }
                    let atLimit = listed.devicesAllowed > 0 && listed.devices.count >= listed.devicesAllowed
                    if (atLimit || listed.overDeviceLimit) && listed.devicesAllowed == DeviceWords.freeDevices {
                        Text("Facets is free on one device. Device linking is a one-time $4.99 and lets you use up to five.")
                            .font(Tokens.Typeface.status)
                        Button(busy == "unlock" ? "Opening billing…" : "Unlock more devices") { unlock() }
                            .disabled(busy != nil)
                    } else if atLimit {
                        Text(DeviceWords.refusal(.deviceLimitReached)).font(Tokens.Typeface.status)
                    }
                }
            }
            if let message {
                Text(message).accessibilityAddTraits(.updatesFrequently)
            }
        }
        .inlineTitle("Devices")
        .confirmationDialog(confirmTitle, isPresented: Binding(get: { confirming != nil }, set: { if !$0 { confirming = nil } }),
                            titleVisibility: .visible) {
            Button(confirming?.handingOver == true ? "Finish without it" : "Remove", role: .destructive) { remove() }
            Button("Keep it", role: .cancel) { confirming = nil }
        }
    }

    private var confirmTitle: String {
        guard let confirming, let listed else { return "" }
        let name = label(confirming, in: listed.devices)
        return confirming.handingOver
            ? "Finish without \(name)? Anything it hasn't sent will be lost."
            : "Remove \(name)? It is signed out and loses your Spaces."
    }

    private func unlock() {
        busy = "unlock"
        Task {
            message = await openAccountBilling(session, .deviceLinking,
                                               opened: "Finish the purchase in your browser. Come back here and add your device once it's done.")
            busy = nil
        }
    }

    private func remove() {
        guard let device = confirming, let devices = listed?.devices else { return }
        confirming = nil
        busy = device.deviceId
        Task {
            let result = await session.removeDevice(device.deviceId)
            message = result?.status == .applied ? "\(label(device, in: devices)) was removed from your account."
                                                 : DeviceWords.refusal(result?.refusal ?? .unavailable)
            await session.reread()
            busy = nil
        }
    }

    private func label(_ device: AccountDeviceDto, in devices: [AccountDeviceDto]) -> String {
        let name = device.name.isEmpty ? "Unnamed device" : device.name
        let same = devices.filter { ($0.name.isEmpty ? "Unnamed device" : $0.name) == name }.sorted { $0.deviceId < $1.deviceId }
        guard same.count > 1, let position = same.firstIndex(where: { $0.deviceId == device.deviceId }) else { return name }
        return "\(name) (\(position + 1))"
    }
}

struct ProfileNameView: View {
    @ObservedObject var session: PhoneSession
    @Environment(\.dismiss) private var dismiss
    @State private var filled = false
    @State private var failed = false
    @State private var saving = false

    var body: some View {
        FacetsForm {
            Section {
                TextField("First name", text: firstName).textContentType(.givenName)
                TextField("Last name", text: lastName).textContentType(.familyName)
            }
            if failed {
                Text("Your name couldn't be saved. Try again.").foregroundStyle(Tokens.Tint.refusal)
            }
            Button(saving ? "Saving…" : "Save") {
                saving = true
                Task {
                    failed = !(await session.updateName(firstName: firstName.wrappedValue, lastName: lastName.wrappedValue))
                    saving = false
                    if !failed { (firstName.wrappedValue, lastName.wrappedValue) = ("", ""); dismiss() }
                }
            }
            .disabled(saving || !filled || firstName.wrappedValue.trimmingCharacters(in: .whitespaces).isEmpty)
        }
        .inlineTitle("Name")
        .onChange(of: profile, initial: true) { _, profile in
            guard !filled else { return }
            if !(firstName.wrappedValue + lastName.wrappedValue).isEmpty { return filled = true }
            guard let profile else { return }
            (firstName.wrappedValue, lastName.wrappedValue, filled) = (profile.firstName, profile.lastName, true)
        }
    }

    private var firstName: Binding<String> { session.typed("profile-first-name") }
    private var lastName: Binding<String> { session.typed("profile-last-name") }

    private var profile: ProfileMetadataDto? { (session.held(.accountStatus) as AccountBootstrapStatusDto?)?.profile }
}

enum DeviceWords {
    static let freeDevices: UInt32 = 1

    static func refusal(_ refusal: AccountDeviceRefusalDto) -> String {
        switch refusal {
        case .deviceLimitReached: "You use Facets on five devices. Remove one to add another."
        case .codeInvalid: "That code isn't a Facets link code. Start again for a new code."
        case .codeExpired: "The code expired before your new device used it. Start again for a new code."
        case .codeUsed: "That code was already used. Start again for a new code."
        case .cancelled: "Adding a device was cancelled. Nothing changed."
        case .otherAccount: "That device is signed in to a different Facets account."
        case .messageRefused: "The new device's answer couldn't be read. Start again for a new code."
        case .locked: "Unlock Facets first, then try again."
        case .connectionRequired: "Adding or removing a device needs the internet. Try again when you're online."
        case .notOneOfYourDevices: "That device isn't on your account any more."
        case .thisDevice: "To stop using Facets on this device, remove it from another of your devices."
        case .removalPending: "The device is being removed. It finishes on its own when Facets reaches the internet."
        case .unavailable: "That didn't finish. Try again."
        }
    }
}
