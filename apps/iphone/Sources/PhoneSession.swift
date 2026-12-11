import Foundation
import SwiftUI
import UIKit

enum SetupStep: Equatable {
    case welcome, profile, unlockKey, recoveryPhrase, finish
    case firstRun(FirstRunStepDto)
}

enum PhonePhase: Equatable {
    case starting
    case setup(SetupStep)
    case locked
    case ready
    case unavailable(String)
    case gate(GateState)
}

struct TodayState {
    var name = ""
    var model: QuerySpacesReadModelResponseDto?
    var thoughts: [QuickThoughtDto] = []
    var notifications: [HomeReadModelNotificationDto] = []
    var sync: SyncStatusDto?
    var dayStartsAt: String?
    var dayEndsAt: String?
    var zone = Instant.zone(nil)
    var items: [OperationalItem] = []
    var backlog: [OperationalItem] = []
    var openToday: [String: UInt32]?
    var unreadSpaces = 0
    var captureSpaceId: String?
    var nextHour: String?

    var spaces: [SpacesReadModelSpaceDto] { model?.spaces ?? [] }
    var publishableSpaces: [SpacesReadModelSpaceDto] { spaces.filter(\.canPublish) }

    func item(_ key: String) -> OperationalItem? { (items + backlog).first { $0.key == key } }

    var day: ClosedRange<Date>? {
        guard let start = dayStartsAt.flatMap(Instant.date), let end = dayEndsAt.flatMap(Instant.date), start < end else { return nil }
        return start...end
    }

    func todayWords(_ space: SpacesReadModelSpaceDto) -> String? {
        guard [.active, .frozen, .viewOnly].contains(space.standing), let openToday else { return nil }
        return switch openToday[space.spaceId] {
        case nil: "Couldn't read today"
        case 0?: "Nothing today"
        case let count?: "\(count) today"
        }
    }

    func captureSpace(picked: String?) -> SpacesReadModelSpaceDto? {
        publishableSpaces.first { $0.spaceId == picked } ?? publishableSpaces.first { $0.spaceId == captureSpaceId }
    }
}

@MainActor
final class PhoneSession: ObservableObject {
    @Published private(set) var phase: PhonePhase = .starting {
        didSet {
            if oldValue == .locked, phase == .ready { sounds.play(.unlock) }
            if oldValue == .ready, phase == .locked { sounds.play(.lock) }
            guard phase != .ready else { return }
            stopDictating()
            heldPass?.cancel()
            heldPass = nil
            heldReads = [:]
            heldAsks = []
            shareLinksSeen = [:]
        }
    }
    @Published private(set) var today = TodayState()
    @Published private(set) var busy = false
    @Published var problem: String?
    @Published private(set) var recoveryPrompt: RecoveryPrompt?
    @Published private(set) var linkPrompt: LinkCodePrompt?
    @Published private(set) var shownCode: ShownLinkCode?
    @Published private(set) var backend: BackendStatusDto?
    @Published private(set) var lockedRecoveryAvailable = false
    @Published private(set) var retirement: DeviceRetirementReasonDto? {
        didSet {
            guard retirement != nil, oldValue == nil else { return }
            BackgroundRefresh.stop()
            PushWakes.stop()
            registeredToken = nil
            pushToken = nil
        }
    }
    @Published private(set) var revision = 0
    @Published private(set) var addForm: AddForm?
    @Published var scratchPads: [String: ScratchDraft] = [:]
    @Published var typedText: [String: String] = [:]
    @Published private(set) var addSheetOpen = false
    @Published private(set) var listening = false
    @Published var showingPendingInvites = false
    @Published var alertDestination: Destination?
    @Published private(set) var addInto: SpaceScope?
    @Published var pendingDelete: PendingDelete?
    @Published private(set) var remindersWontAlert = false
    @Published private(set) var notificationsUndecided = false
    @Published private(set) var signInClosings = 0
    @Published private(set) var deviceSettings: DeviceSettingsDto?

    private(set) var host: FacetsHost
    let lockTimer: LockTimer
    var opener: HostOpener?
    @Published var runningVault: VaultAction?
    @Published var phraseEntry: PhraseEntryPrompt?
    private var pendingLinkPrompt: LinkCodePrompt?
    private var pendingPhraseEntry: PhraseEntryPrompt?
    let notifications = ReminderNotifications()
    let sounds = FacetsSounds(cornersMs: BlossomDesign.cornersMs)
    let dictation = Dictation()
    private var notificationSound: String?
    private var setupReached = SetupStep.welcome
    private let firstSpaceMutationId = "space-\(UUID().uuidString)"
    private var pushToken: String?
    private var registeredToken: String?
    lazy var documentEditor = DocumentEditorHost(session: self)
    @Published var heldReads: [HeldRead: Any] = [:]
    var heldAsks: Set<HeldRead> = []
    var shareLinksSeen: [String: [FileShareLinkDto]] = [:]
    var heldPass: Task<Void, Never>?
    private var todayReadsStarted = 0
    private let reminderWrites = InOrder()
    private let addDraftWrites = InOrder()
    private var addDraftRead = false

    init(host: FacetsHost, lockTimer: LockTimer) {
        self.host = host
        self.lockTimer = lockTimer
    }

    func refresh() async {
        notificationsUndecided = !(await notifications.decided())
        switch await read(onScreen: true, { try await (host.facetsBackendStatus(), host.facetsAccountQueryStatus()) }) {
        case let .failure(unavailable):
            phase = .unavailable(unavailable.words)
        case let .success((backend, status)):
            self.backend = backend
            let opened = phase != .ready
            phase = phase(for: status, backend: backend)
            if phase == .setup(.firstRun(.notifications)), !notificationsUndecided, await finishFirstRun(.notifications) { return }
            if locks { await loadDeviceSettings() }
            if phase == .ready {
                if opened { await loadSounds() }
                await loadToday()
                Task.detached(priority: .utility) { [host] in try? await host.facetsWarmCaptureParser() }
                await readAddDraft()
            }
        }
    }

    private func phase(for status: AccountStatusDto, backend: BackendStatusDto) -> PhonePhase {
        if let reason = backend.unsupportedReason {
            return GateState(unsupportedReason: reason).map(PhonePhase.gate) ?? .unavailable(AccountWords.unavailable(reason))
        }
        switch status {
        case let .lockedBootstrap(state, _, unlockKeyAvailable, recoveryAvailable, retirement):
            self.retirement = retirement
            self.lockedRecoveryAvailable = recoveryAvailable
            if state == .transferPending { return .gate(.moveHere) }
            switch state {
            case .uninitialized: return .setup(setupReached)
            case .onboarding where !unlockKeyAvailable: return .setup(.unlockKey)
            case .unavailable: return .unavailable("Facets can't open its data on this iPhone.")
            default: return .locked
            }
        case let .full(status):
            retirement = status.retirementReason
            lockedRecoveryAvailable = false
            if status.accountLink.state == .linked { Task { await registerPushes() } }
            if backend.state == .paused { return .gate(.grantRevoked) }
            if status.onboardingComplete { return status.firstRunStep.map { .setup(.firstRun($0)) } ?? .ready }
            return .setup(status.recoveryPhrase.confirmedAt == nil ? .recoveryPhrase : .finish)
        }
    }

    func startOver() async {
        setupReached = .welcome
        await run(.startOver)
        if phase != .setup(.welcome) { problem = AccountWords.startOverFailed }
    }

    func startFresh() {
        setupReached = .profile
        phase = .setup(.profile)
    }

    func beginSetup(firstName: String, lastName: String, email: String) async {
        let profile = ProfileMetadataDto(
            firstName: firstName, lastName: lastName,
            email: email.isEmpty ? nil : email, profilePictureRef: nil)
        busy = true
        defer { busy = false }
        let begun = await read(refusal: CommandWords.refusal) { try await host.facetsAccountBeginBootstrap(request: .init(profile: profile)) }
        await refresh()
        guard begun.value != nil else { return }
        setupReached = .unlockKey
        phase = .setup(.unlockKey)
    }

    func createUnlockKey() async {
        busy = true
        defer { busy = false }
        await read(refusal: CommandWords.refusal) { try await host.facetsAccountCreateUnlockKey() }
        await refresh()
    }

    func showRecoveryPhrase() async {
        busy = true
        defer { busy = false }
        await read(refusal: { $0.status == .failed ? "Facets couldn't confirm your recovery phrase. Try again." : nil }) {
            try await host.facetsAccountRevealRecoveryPhrase()
        }
        await refresh()
    }

    func finishSetup() async {
        guard case let .full(status) = await read({ try await self.host.facetsAccountQueryStatus() }).value else { return }
        guard let profile = status.profile else {
            problem = "Facets couldn't read your profile. Try again."
            return
        }
        busy = true
        defer { busy = false }
        await read(refusal: CommandWords.refusal) { try await host.facetsAccountSaveProfileIntent(request: .init(profile: profile)) }
        await refresh()
    }

    @discardableResult func finishFirstRun(_ step: FirstRunStepDto) async -> Bool {
        busy = true
        defer { busy = false }
        let finished = await read(refusal: CommandWords.refusal) {
            try await host.facetsAccountFinishFirstRunStep(request: .init(step: step))
        }.value != nil
        await refresh()
        return finished
    }

    func turnOnNotifications() async {
        remindersWontAlert = !(await notifications.allowed(asking: true))
        notificationsUndecided = false
        if phase == .setup(.firstRun(.notifications)) { await finishFirstRun(.notifications) } else { await rescheduleReminders() }
    }

    func createFirstSpace(named name: String) async {
        guard !name.isEmpty else { return problem = "Space name is required." }
        guard await createSpace(named: name, clientMutationId: firstSpaceMutationId) != nil else { return }
        await finishFirstRun(.firstSpace)
    }

    func present(_ prompt: RecoveryPrompt) { recoveryPrompt = prompt }

    func present(_ prompt: LinkCodePrompt) {
        pendingLinkPrompt = prompt
        SyncLinkBrowser.shared.afterDismissal { [weak self] in
            guard let self, self.pendingLinkPrompt?.id == prompt.id else { return }
            self.pendingLinkPrompt = nil
            self.linkPrompt = prompt
        }
    }

    func answerLinkPrompt(_ answer: NativeDeviceLinkAnswer) {
        if let pending = pendingLinkPrompt {
            pendingLinkPrompt = nil
            pending.finish(answer)
        }
        linkPrompt?.finish(answer)
        linkPrompt = nil
    }

    func present(_ shown: ShownLinkCode) { shownCode = shown }

    func answerShownCode(_ status: String) {
        shownCode?.finish(status)
        shownCode = nil
    }

    func addDevice() async {
        busy = true
        defer { busy = false }
        await read(refusal: { $0.status == .applied ? nil : LinkWords.refusal($0.refusal) }) { try await host.facetsAccountAddDevice() }
    }

    func linkThisDevice() async {
        busy = true
        defer { busy = false }
        await read(refusal: { $0.status == .applied ? nil : LinkWords.refusal($0.refusal) }) {
            try await host.facetsVaultLinkThisDevice()
        }
        await refresh()
    }

    func answerRecoveryPrompt(_ answer: RecoveryPrompt.Answer) {
        recoveryPrompt?.finish(answer)
        recoveryPrompt = nil
    }

    func present(_ prompt: PhraseEntryPrompt) {
        pendingPhraseEntry = prompt
        SyncLinkBrowser.shared.afterDismissal { [weak self] in
            guard let self, self.pendingPhraseEntry?.id == prompt.id else { return }
            self.pendingPhraseEntry = nil
            self.phraseEntry = prompt
        }
    }

    func answerPhraseEntry(_ words: [String]?) {
        if let pending = pendingPhraseEntry {
            pendingPhraseEntry = nil
            pending.finish(words)
        }
        phraseEntry?.finish(words)
        phraseEntry = nil
    }

    func unlock() async {
        busy = true
        defer { busy = false }
        await read(refusal: { $0.status == .unavailable ? AccountWords.unlockFailure($0.unavailableReason) : nil }) {
            try await host.facetsVaultUnlock()
        }
        await refresh()
    }

    func replaceHost(_ host: FacetsHost) {
        self.host = host
        setupReached = .welcome
    }

    func lock() async {
        answerRecoveryPrompt(nil)
        answerShownCode("closed")
        answerPhraseEntry(nil)
        guard locks else { return }
        await sendPendingDelete()
        phase = .locked
        await read(refusal: CommandWords.refusal) { try await host.facetsVaultLock() }
        await refresh()
    }

    private var locks: Bool {
        switch phase {
        case .ready, .setup(.recoveryPhrase), .setup(.finish), .setup(.firstRun): true
        default: false
        }
    }

    func leftApp() {
        lockTimer.left()
        stopDictating()
    }

    func finishLeaving() async {
        await sendPendingDelete()
        await addDraftWrites.settled()
        guard !Task.isCancelled else { return }
        let outcome = await read { try await self.host.appLeaving(withinMs: 25_000) }.value
        guard !Task.isCancelled else { return }
        if outcome == .newData {
            await rescheduleReminders()
        } else {
            await remindersSettled()
        }
    }

    func returned() async {
        if lockTimer.mustUnlockOnReturn() {
            await lock()
        } else if phase == .ready {
            notificationsUndecided = !(await notifications.decided())
            await read { try await host.appReturned() }
            await loadToday()
        }
    }

    func loadToday() async {
        todayReadsStarted += 1
        let started = todayReadsStarted
        guard case let (snapshot, onDay)? = await read({
            let snapshot = try await host.facetsAppRuntimeSnapshotQuery()
            return (snapshot, try await host.facetsSpaceOperationalDayLoad(request: .init(
                spaceIds: (snapshot.spaces?.spaces ?? []).map(\.spaceId), deviceTimeZone: TimeZone.current.identifier, range: .today)))
        }).value else { return }
        let sync = await read { try await self.host.facetsSyncStatus() }.value
        guard started == todayReadsStarted else { return }
        let places = RecordPlaces(snapshot.spaces)
        let items = (onDay.overdue + Array(onDay.days.prefix(1))).flatMap { day in day.items.map { OperationalItem($0, place: places($0), on: day) } }
        today = TodayState(
            name: snapshot.profile?.profile.name ?? "", model: snapshot.spaces,
            thoughts: snapshot.home?.quickThoughts ?? [], notifications: snapshot.home?.notifications ?? [],
            sync: sync, dayStartsAt: onDay.days.first?.startsAt, dayEndsAt: onDay.days.first?.endsAt,
            zone: Instant.zone(onDay.timeZone),
            items: items.filter { !$0.backlog }, backlog: items.filter(\.backlog),
            openToday: Dictionary(onDay.openToday.filter { $0.sourceProjectId == nil }.map { ($0.spaceId, $0.count) }, uniquingKeysWith: +),
            unreadSpaces: Int(onDay.unreadableSpaces), captureSpaceId: onDay.captureSpaceId, nextHour: onDay.nextHour)
        revision += 1
        refreshHeld()
        Task { await rescheduleReminders() }
    }

    func syncLinkSignInClosed() {
        signInClosings += 1
        Task { await cancelRecovery() }
    }

    func startPushes() {
        PushWakes.start()
    }

    func pushTokenArrived(_ token: String) async {
        pushToken = token
        await registerPushes()
    }

    private func registerPushes() async {
        guard let token = pushToken, token != registeredToken, retirement == nil else { return }
        guard await read({ try await self.host.registerForPushes(apnsToken: token, development: Self.pushesInDevelopment) }).value == true else { return }
        registeredToken = token
    }

    private static let pushesInDevelopment: Bool = {
        #if targetEnvironment(simulator)
        return true
        #else
        guard let url = Bundle.main.url(forResource: "embedded", withExtension: "mobileprovision"),
              let data = FileManager.default.contents(atPath: url.path),
              let profile = String(data: data, encoding: .isoLatin1) else { return false }
        return profile.range(of: #"aps-environment</key>\s*<string>development"#, options: .regularExpression) != nil
        #endif
    }()

    func syncInBackground() async -> BackgroundSyncOutcome {
        let outcome = await read { try await self.host.backgroundSync(withinMs: 25_000) }.value ?? .failed
        await registerPushes()
        await rescheduleReminders()
        return outcome
    }

    func answer(_ alert: TappedAlert, actionId: String?, title: String) async {
        let response: AlertResponseDto? = if let actionId {
            await read { try await self.host.alertResponse(actionId: actionId, deviceTimeZone: TimeZone.current.identifier) }.value ?? nil
        } else { .open }
        switch response {
        case .open?: alertDestination = alert.destination
        case let .act(action)?: await reminderAlertAction(alert.request(action), title: title)
        case nil: break
        }
    }

    func reminderAlertAction(_ request: ReminderAlertActionRequestDto, title: String) async {
        let answer = await read(refusal: { status in
            switch status {
            case .applied?, .appliedNoop?, .replayed?: nil
            case nil: "Facets couldn't open your data from the alert, so this reminder didn't change. Open Facets and try again."
            case .refused?, .denied?, .unavailable?: "Facets couldn't change this reminder from the alert. Open it in Facets and try again."
            }
        }) { try await host.reminderAlertAction(request: request, withinMs: 25_000) }
        if let reason = answer.words,
           let words = await read({ try await self.host.alertNotApplied(alertId: request.reminderId, title: title, reason: reason) }).value {
            await showNotice("alert-not-applied.\(UUID().uuidString)", words: words, opensPendingInvites: false, alert: nil)
        }
        await rescheduleReminders()
    }

    func showNotice(_ notificationId: String, words: NoticeWords, opensPendingInvites: Bool, alert: NoticeAlert?) async {
        let show = deviceSettings?.notificationShow ?? .nothing
        await read {
            try await self.notifications.notice(notificationId, words: words, show: show,
                                                opensPendingInvites: opensPendingInvites, alert: alert)
        }
    }

    func rescheduleReminders() async {
        await reminderWrites.run { await self.replaceReminders() }
    }

    func remindersSettled() async {
        await reminderWrites.settled()
    }

    private func replaceReminders() async {
        guard let upcoming = await read({ try await self.host.facetsRemindersQueryUpcoming(
            deviceTimeZone: TimeZone.current.identifier,
            deviceTwentyFourHour: [.zeroToTwentyThree, .oneToTwentyFour].contains(Locale.autoupdatingCurrent.hourCycle)) }).value,
              let settings = await read({ try await self.host.deviceSettings() }).value else { return }
        remindersWontAlert = !(await notifications.replaceAll(with: upcoming.reminders.map(ScheduledReminder.init),
                                                              categories: upcoming.categories,
                                                              show: settings.notificationShow, sound: notificationSound))
    }

    func loadSounds() async {
        let settings = await read(onScreen: true) {
            try await self.host.facetsAccountQuerySettings(request: .init(deviceTimeZone: TimeZone.current.identifier))
        }.value
        guard case let .onOff(on)? = settings?.settings.first(where: { $0.setting == .sounds })?.value, sounds.turn(on) else { return }
        notificationSound = await read(onScreen: true) {
            try await self.host.facetsNotificationSoundSave(request: .init(
                samples: on ? self.sounds.notification : nil, sampleRate: UInt32(SoundVoice.sampleRate)))
        }.value?.fileName
        await rescheduleReminders()
    }

    private func loadDeviceSettings() async {
        deviceSettings = await read { try await self.host.deviceSettings() }.value
        lockTimer.seconds = deviceSettings?.lockAfterSeconds
    }

    func saveDeviceSettings(lockAfter: DeviceLockAfterDto? = nil, notificationShow: DeviceNotificationShowDto? = nil) async {
        guard let current = deviceSettings else { return }
        let saved = await read {
            try await self.host.saveDeviceSettings(
                lockAfter: lockAfter ?? current.lockAfter, notificationShow: notificationShow ?? current.notificationShow)
        }.value
        guard let saved else { return }
        deviceSettings = saved
        lockTimer.seconds = saved.lockAfterSeconds
        if notificationShow != nil { await rescheduleReminders() }
    }

    func openAddSheet(_ kind: AddKind?, into scope: SpaceScope? = nil) {
        addSheetOpen = true
        addInto = scope
        if addForm == nil { addForm = AddForm() }
        if let scope, !scope.isEverySpace {
            addForm?.spaceId = scope.spaceId
            addForm?.projectId = scope.projectId
        }
        if let kind, var form = addForm { form.pick(kind); keepAddForm(form) }
    }

    func keepAddForm(_ form: AddForm) {
        guard addSheetOpen else { return }
        if form.kind != addForm?.kind || form.sentence != addForm?.sentence { keepAddDraft(form) }
        addForm = form
    }

    func moveAddStart(to start: Date) {
        guard var form = addForm else { return }
        let (was, end) = (form.draft.start, form.draft.end)
        form.draft.start = start
        keepAddForm(form)
        guard let end else { return }
        Task {
            guard let moved = await read({ try await self.host.facetsEventEndAfterStartMoves(request: .init(
                startAt: Instant.text(was), endAt: Instant.text(end), movedStartAt: Instant.text(start),
                timezone: TimeZone.current.identifier)) }).value,
                let date = moved.endAt.flatMap(Instant.date), addForm?.draft.start == start, addForm?.draft.end == end else { return }
            addForm?.draft.end = date
        }
    }

    func typed(_ field: String) -> Binding<String> {
        Binding(get: { self.typedText[field] ?? "" }, set: { self.typedText[field] = $0 })
    }

    func dictate() {
        openAddSheet(nil)
        let before = addForm?.sentence.trimmingCharacters(in: .whitespaces) ?? ""
        listening = true
        dictation.start { [weak self] in
            guard let self else { return }
            let said = await read(or: "Dictation stopped. Try again.", onScreen: true) {
                try await self.dictation.listen { words in
                    guard var form = self.addForm else { return }
                    form.sentence = before.isEmpty ? words : "\(before) \(words)"
                    self.keepAddForm(form)
                }
            }
            guard !Task.isCancelled else { return }
            listening = false
            let words: String? = switch said { case let .success(words): words; case let .failure(unavailable): unavailable.words }
            if let words { problem = words }
        }
    }

    func stopDictating() {
        dictation.stop()
        listening = false
    }

    func closeAddSheet() {
        stopDictating()
        addSheetOpen = false
        addInto = nil
        addForm = nil
        keepAddDraft(nil)
    }

    private func readAddDraft() async {
        guard !addDraftRead, let draft = await read({ try await self.host.addDraft() }).value else { return }
        addDraftRead = true
        guard let draft, addForm == nil else { return }
        addForm = AddForm(kind: draft.kind, sentence: draft.sentence)
        addSheetOpen = true
    }

    private func keepAddDraft(_ form: AddForm?) {
        let draft = form.map { AddDraftDto(kind: $0.kind, sentence: $0.sentence) }
        Task { await addDraftWrites.run { await self.read { try await self.host.saveAddDraft(draft: draft) } } }
    }

    func createSpace(named name: String, clientMutationId: String = "space-\(UUID().uuidString)") async -> String? {
        let created = await read(refusal: { ($0.denialReason ?? $0.unavailableReason).map(SpaceWords.refusal) }) {
            try await host.facetsSpacesCreateSpace(
                request: .init(name: name, clientMutationId: clientMutationId, presentation: nil))
        }
        await loadToday()
        return created.value?.spaceId
    }

    func saveRecord(_ mutation: SpaceOperationalMutationDto, in spaceId: String, clientMutationId: String) async -> String? {
        let saved = await read(onScreen: true, refusal: { result in
            switch result.status {
            case .applied, .appliedNoop, .replayed: nil
            case .refused: RecordWords.refusal(result.refusal)
            case .denied, .unavailable: result.unavailableReason.map(SpaceWords.refusal) ?? "Facets couldn't save this. Try again."
            }
        }) {
            try await host.facetsSpaceOperationalSurfaceApplyMutation(request: .init(
                spaceId: spaceId, clientMutationId: clientMutationId, mutation: mutation, authoredAt: nil))
        }
        await loadToday()
        return saved.words
    }

    func dismissThought(_ thoughtId: String) async {
        let dismissed = await read(refusal: {
            $0.status == .applied ? nil : $0.unavailableReason.map(SpaceWords.refusal) ?? "Facets couldn't dismiss this quick thought. Try again."
        }) {
            try await host.facetsShellDismissQuickThought(request: .init(itemId: thoughtId, clientMutationId: mutationId("quick-thought-dismiss")))
        }
        if dismissed.value != nil { await loadToday() }
    }

    func saveThought(_ text: String, clientMutationId: String) async -> Bool {
        let saved = await read(refusal: { $0.status == .applied ? nil : $0.unavailableReason.map(SpaceWords.refusal) ?? $0.message }) {
            try await host.facetsSubmitCapture(request: .init(
                clientMutationId: clientMutationId, sourceText: text,
                draft: .thought(text: text), nowIso: nil, timezone: TimeZone.current.identifier,
                locale: Locale.current.identifier, scope: .home(label: "Home"), captureApplyCapability: nil, assigneeMemberIds: []))
        }
        await loadToday()
        if saved.value != nil { sounds.play(.done) }
        return saved.value != nil
    }

    func preview(_ text: String, as kind: AddKind?, picked: (at: String?, endAt: String?),
                 in space: SpacesReadModelSpaceDto?) async -> CapturePreviewResultDto? {
        await read { try await self.host.facetsPreviewCapture(request: .init(
            text: kind.map { "\($0.title.lowercased()): \(text)" } ?? text, nowIso: nil, timezone: TimeZone.current.identifier,
            locale: Locale.current.identifier, knownAssignees: nil, scope: space.map { .space(label: $0.name, spaceId: $0.spaceId) },
            pickedTimeAt: picked.at, pickedEndTimeAt: picked.endAt)) }.value
    }

    @discardableResult
    func read<Value>(or fallback: String = PhoneSession.tryAgain, onScreen: Bool = false, reloads: Bool = false,
                     refusal: (Value) -> String? = { _ in nil }, _ body: () async throws -> Value) async -> Result<Value, Unavailable> {
        defer { if reloads { Task { await loadToday() } } }
        let words: String
        do {
            let value = try await body()
            guard let refused = refusal(value) else { return .success(value) }
            sounds.play(.error)
            words = refused
        } catch NativeBridgeError.Locked {
            await refresh()
            return .failure(Unavailable(words: describe(NativeBridgeError.Locked)))
        } catch {
            words = describe(error, or: fallback)
        }
        if !onScreen { problem = words }
        return .failure(Unavailable(words: words))
    }

    nonisolated static let tryAgain = "Something went wrong. Try again."

    func describe(_ error: Error, or fallback: String = PhoneSession.tryAgain) -> String {
        switch error as? NativeBridgeError {
        case .Locked?: "Facets is locked."
        case let .Refused(reason)?: SpaceWords.refusal(reason)
        default: fallback
        }
    }
}

struct Unavailable: Error {
    let words: String
}

extension Result where Failure == Unavailable {
    var value: Success? {
        guard case let .success(value) = self else { return nil }
        return value
    }

    var words: String? {
        guard case let .failure(unavailable) = self else { return nil }
        return unavailable.words
    }
}

@MainActor
final class InOrder {
    private var last: Task<Void, Never>?

    func run(_ work: @escaping @MainActor () async -> Void) async {
        let previous = last
        let next = Task { @MainActor in
            await previous?.value
            await work()
        }
        last = next
        await next.value
    }

    func settled() async {
        await last?.value
    }
}
