import SwiftUI
import UIKit

enum PhoneApp {
    static func open(_ url: URL) async { await UIApplication.shared.open(url) }

    static var keyWindow: UIWindow? {
        UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }.first
    }
}

final class PhonePlatform: NativePlatform, @unchecked Sendable {
    weak var session: PhoneSession?

    func runtimeUpdated(editorEventJson: String) {
        Task { @MainActor in
            self.session?.documentEditor.runtimeUpdated(editorEventJson)
            await self.session?.refresh()
        }
    }

    func openFile(path: String) -> Bool {
        FileHandoff.open(URL(fileURLWithPath: path))
        return true
    }

    func openUrl(url: String, returnAddress: String?) -> Bool {
        guard let url = URL(string: url) else { return false }
        DispatchQueue.main.async {
            guard let returnAddress = returnAddress.flatMap(URL.init(string:)) else { return UIApplication.shared.open(url) }
            SyncLinkBrowser.shared.open(url, returningTo: returnAddress) { callback in
                Task { await self.session?.receiveSyncLink(callback) }
            } closed: {
                Task { @MainActor in self.session?.syncLinkSignInClosed() }
            }
        }
        return true
    }

    func pickFile(kind: PickedFileKind) -> String? { FileHandoff.pickFile(kind) }

    func chooseSaveDestination(kind: PickedFileKind, suggestedFileName: String) -> String? {
        FileHandoff.chooseSaveDestination(suggestedName: suggestedFileName)
    }

    func renderDocumentPdf() -> Data? {
        let rendered = DispatchSemaphore(value: 0)
        var pdf: Data?
        DispatchQueue.main.async {
            pdf = MainActor.assumeIsolated { self.session?.documentEditor.renderPDF() }
            rendered.signal()
        }
        rendered.wait()
        return pdf
    }

    func nativeFilePaths(source: EmbedNativeFilesSourceDto) -> [String] { [] }

    func remindersChanged() {
        Task { @MainActor in await self.session?.rescheduleReminders() }
    }

    func remindersWithdrawn() {
        Task { @MainActor in await self.session?.notifications.withdrawAll() }
    }

    func showNotification(notificationId: String, words: NoticeWords, opensPendingInvites: Bool, alert: NoticeAlert?) {
        Task { @MainActor in
            await self.session?.showNotice(notificationId, words: words, opensPendingInvites: opensPendingInvites, alert: alert)
        }
    }
}

final class PhoneVerificationWordsScreen: NativeVerificationWordsScreen, @unchecked Sendable {
    func compare(request: NativeWordComparison) -> Bool { WordComparison.compare(request) }
}

@MainActor
func openPhoneSession(unlockKey: (String) -> NativePlatformUnlockKey = phoneUnlockKey) -> PhoneSession {
    let directory = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        .appendingPathComponent("Facets")
    let protection: [FileAttributeKey: Any] = [.protectionKey: FileProtectionType.completeUntilFirstUserAuthentication]
    var unprepared: Error?
    do {
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true, attributes: protection)
        try FileManager.default.setAttributes(protection, ofItemAtPath: directory.path)
    } catch {
        unprepared = error
    }
    let platform = PhonePlatform()
    let screen = PhoneRecoveryPhraseScreen()
    let linkScreen = PhoneDeviceLinkScreen()
    let opener = HostOpener(directory: directory.path, platform: platform,
                            unlockKey: unlockKey(directory.path), screen: screen,
                            linkScreen: linkScreen, wordsScreen: PhoneVerificationWordsScreen())
    let session = PhoneSession(host: opener.open(), lockTimer: LockTimer())
    session.opener = opener
    session.problem = unprepared.map { session.describe($0, or: "Facets couldn't protect its folder on this iPhone.") }
    BackgroundRefresh.session = session
    PushWakes.session = session
    session.startPushes()
    platform.session = session
    screen.session = session
    linkScreen.session = session
    return session
}

func phoneUnlockKey(_ directory: String) -> NativePlatformUnlockKey {
    #if targetEnvironment(simulator)
    return SimulatorStandInUnlockKey(directory: directory)
    #else
    return SecureEnclavePlatformUnlockKey()
    #endif
}

struct PhoneRoot: View {
    @ObservedObject var session: PhoneSession
    @Environment(\.scenePhase) private var scenePhase
    @State private var stayAwake = UIBackgroundTaskIdentifier.invalid
    @State private var leavingTask: Task<Void, Never>?

    var body: some View {
        ZStack {
            content.zIndex(session.phase == .locked ? 1 : 0)
            BlossomCover(open: blossomOpen, ready: session.phase == .ready && !session.busy)
        }
            .headerProminence(.increased)
            .alert("Facets", isPresented: Binding(get: { session.problem != nil }, set: { if !$0 { session.problem = nil } })) {
                Button("OK", role: .cancel) {}
            } message: {
                Text(session.problem ?? "")
            }
            .fullScreenCover(item: Binding(get: { session.recoveryPrompt }, set: { _ in })) { prompt in
                RecoveryPhraseView(session: session, prompt: prompt) { session.answerRecoveryPrompt($0) }
            }
            .sheet(item: Binding(get: { session.linkPrompt }, set: { _ in })) { prompt in
                LinkCodeView(prompt: prompt) { session.answerLinkPrompt($0) }
            }
            .platformPrompts(session)
            .phoneLook()
            .environment(\.locale, session.timeLocale)
            .environment(\.timeZone, session.today.zone)
            .task {
                await session.refresh()
                session.documentEditor.start()
            }
            .onChange(of: scenePhase) { _, phase in
                switch phase {
                case .background:
                    session.leftApp()
                    BackgroundRefresh.schedule()
                    beginBackgroundLeave()
                case .active:
                    endBackgroundTime()
                    Task { await session.returned() }
                default: break
                }
            }
            .onReceive(NotificationCenter.default.publisher(for: UIApplication.significantTimeChangeNotification)) { _ in
                guard session.phase == .ready else { return }
                Task { await session.loadToday() }
            }
            .onReceive(NotificationCenter.default.publisher(for: UIApplication.protectedDataDidBecomeAvailableNotification)) { _ in
                guard case .unavailable = session.phase else { return }
                Task { await session.reopen() }
            }
    }

    private func beginBackgroundLeave() {
        endBackgroundTime()
        let taskId = UIApplication.shared.beginBackgroundTask(withName: "facets.leave") {
            endBackgroundTime()
        }
        stayAwake = taskId
        leavingTask = Task {
            defer {
                if stayAwake == taskId {
                    endBackgroundTime()
                }
            }
            await session.finishLeaving()
        }
    }

    private func endBackgroundTime() {
        leavingTask?.cancel()
        leavingTask = nil
        guard stayAwake != .invalid else { return }
        UIApplication.shared.endBackgroundTask(stayAwake)
        stayAwake = .invalid
    }

    private var blossomOpen: Bool? {
        switch session.phase {
        case .locked: false
        case .ready: true
        default: nil
        }
    }

    @ViewBuilder private var content: some View {
        switch session.phase {
        case .starting: Color.clear
        case let .setup(step): SetupView(session: session, step: step)
        case .locked: LockedView(session: session)
        case .ready: TodayView(session: session)
        case let .unavailable(words): UnavailableView(session: session, message: words)
        case let .gate(state): GateView(session: session, state: state)
        }
    }
}

extension View {
    func phoneLook() -> some View {
        tint(Tokens.Tint.text).foregroundStyle(Tokens.Tint.text, Tokens.Tint.secondary).font(Tokens.Typeface.body)
    }
}
