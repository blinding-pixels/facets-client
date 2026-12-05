import AppKit
import CoreText
import Darwin
import Dispatch
import Foundation
import PDFKit
import UniformTypeIdentifiers

private let nativeRecoveryPhraseTimeoutSeconds = 600
private let recoveryPhrasePDFWarning =
    "Anyone with this document can access your vault. Store it securely."

@MainActor
private enum FacetsRecoveryPhraseStyle {
    static let background = NSColor(
        deviceRed: 252.0 / 255.0,
        green: 249.0 / 255.0,
        blue: 242.0 / 255.0,
        alpha: 1
    )
    static let text = NSColor(
        deviceRed: 28.0 / 255.0,
        green: 28.0 / 255.0,
        blue: 24.0 / 255.0,
        alpha: 1
    )
    static let secondaryText = NSColor(
        deviceRed: 85.0 / 255.0,
        green: 72.0 / 255.0,
        blue: 60.0 / 255.0,
        alpha: 1
    )
    static let accent = NSColor(
        deviceRed: 172.0 / 255.0,
        green: 0,
        blue: 35.0 / 255.0,
        alpha: 1
    )
    static let onAccent = background
    static let fieldBackground = NSColor(
        deviceRed: 246.0 / 255.0,
        green: 243.0 / 255.0,
        blue: 236.0 / 255.0,
        alpha: 1
    )
    static let fieldBorder = NSColor(
        deviceRed: 229.0 / 255.0,
        green: 226.0 / 255.0,
        blue: 219.0 / 255.0,
        alpha: 1
    )
    static let danger = NSColor(
        deviceRed: 148.0 / 255.0,
        green: 20.0 / 255.0,
        blue: 40.0 / 255.0,
        alpha: 1
    )

    static let headingFamily = "Newsreader"
    static let bodyFamily = "Manrope"
    private static let headingFontName = "NewsreaderRoman-Bold"
    private static let bodyRegularFontName = "Manrope-Regular"
    private static let bodyBoldFontName = "Manrope-Bold"
    static let titleSize: CGFloat = 36
    static let bodySize: CGFloat = 16
    static let fieldSize: CGFloat = 16
    static let labelSize: CGFloat = 11
    static let buttonSize: CGFloat = 14
    static let controlCornerRadius: CGFloat = 2
    static let pageInset: CGFloat = 48
    private static var didRegisterBundledFonts = false

    static func registerBundledFonts() {
        guard !didRegisterBundledFonts else {
            return
        }
        for resource in ["manrope-latin", "newsreader-normal-latin"] {
            guard let url = Bundle.main.url(
                forResource: resource,
                withExtension: "woff2",
                subdirectory: "native-fonts"
            ) else {
                return
            }
            _ = CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil)
        }
        didRegisterBundledFonts = [
            headingFontName,
            bodyRegularFontName,
            bodyBoldFontName,
        ].allSatisfy { NSFont(name: $0, size: bodySize) != nil }
    }

    static func headingFont() -> NSFont {
        headingFont(size: titleSize)
    }

    static func headingFont(size: CGFloat) -> NSFont {
        NSFont(name: headingFontName, size: size)
            ?? NSFont(name: "New York", size: size)
            ?? NSFont.systemFont(ofSize: size, weight: .bold)
    }

    static func bodyFont() -> NSFont {
        bodyFont(size: bodySize)
    }

    static func bodyFont(
        size: CGFloat,
        weight: NSFont.Weight = .regular
    ) -> NSFont {
        let fontName = weight == .regular ? bodyRegularFontName : bodyBoldFontName
        return NSFont(name: fontName, size: size)
            ?? NSFont.systemFont(ofSize: size, weight: weight)
    }

    static func styleContentView(_ view: NSView) {
        view.wantsLayer = true
        view.layer?.backgroundColor = background.cgColor
    }

    static func stylePrimaryButton(_ button: NSButton) {
        button.isBordered = false
        button.wantsLayer = true
        button.layer?.backgroundColor = accent.cgColor
        button.layer?.cornerRadius = controlCornerRadius
        button.font = bodyFont(size: buttonSize, weight: .bold)
        button.contentTintColor = onAccent
        button.attributedTitle = NSAttributedString(
            string: button.title,
            attributes: [
                .font: bodyFont(size: buttonSize, weight: .bold),
                .foregroundColor: onAccent,
            ]
        )
    }

    static func styleSecondaryButton(_ button: NSButton) {
        button.isBordered = false
        button.wantsLayer = true
        button.layer?.backgroundColor = fieldBackground.cgColor
        button.layer?.borderColor = fieldBorder.cgColor
        button.layer?.borderWidth = 1
        button.layer?.cornerRadius = controlCornerRadius
        button.font = bodyFont(size: buttonSize, weight: .bold)
        button.contentTintColor = text
        button.attributedTitle = NSAttributedString(
            string: button.title,
            attributes: [
                .font: bodyFont(size: buttonSize, weight: .bold),
                .foregroundColor: text,
            ]
        )
    }
}

struct RecoveryPhraseNativeRequest: Decodable {
    let ceremonyId: UInt64
    let words: [String]
    let challengeSlots: [RecoveryPhraseChallengeSlot]
    let validWords: [String]
    let replacesEarlierPhrase: Bool
}

struct RecoveryPhraseRestoreNativeRequest: Decodable {
    let ceremonyId: UInt64
    let purpose: RecoveryPhraseEntryPurpose
    let wordCount: Int
    let validWords: [String]
}

enum RecoveryPhraseEntryPurpose: String, Decodable {
    case accountRecovery = "account-recovery"
    case backupSave = "backup-save"
    case backupRestore = "backup-restore"
    case accountDeletion = "account-deletion"

    var copy: RecoveryPhraseEntryCopy {
        switch self {
        case .accountRecovery:
            return RecoveryPhraseEntryCopy(
                title: "Restore local access",
                help: "A native macOS window. Enter recovery phrase words to restore local access.",
                instructions: "Enter the recovery phrase in this native window. The words are not sent to the webview.",
                confirm: "Restore local access"
            )
        case .backupSave:
            return RecoveryPhraseEntryCopy(
                title: "Save encrypted backup",
                help: "A native macOS window. Enter recovery phrase words to authorize a local backup.",
                instructions: "Enter the recovery phrase to authorize this local encrypted backup. The words are not sent to the webview.",
                confirm: "Authorize backup"
            )
        case .backupRestore:
            return RecoveryPhraseEntryCopy(
                title: "Restore encrypted backup",
                help: "A native macOS window. Enter recovery phrase words to unlock a local backup.",
                instructions: "Enter the recovery phrase to unlock this local encrypted backup. The words are not sent to the webview.",
                confirm: "Unlock backup"
            )
        case .accountDeletion:
            return RecoveryPhraseEntryCopy(
                title: "Delete your account",
                help: "A native macOS window. Enter recovery phrase words to confirm deleting your account.",
                instructions: "Enter the recovery phrase to delete your account and its backups from Facets' servers. Your data on this Mac stays. The words are not sent to the webview.",
                confirm: "Delete account"
            )
        }
    }
}

func recoveryPhraseRevealInstructions(replacesEarlierPhrase: Bool) -> String {
    if replacesEarlierPhrase {
        return "This new phrase replaces your earlier one, which no longer works. Write these 24 words down in order and keep them somewhere safe."
    }
    return "Write these 24 words down in order and keep them somewhere safe. If you lose this phrase, we cannot help you recover your data."
}

struct RecoveryPhraseEntryCopy: Equatable {
    let title: String
    let help: String
    let instructions: String
    let confirm: String
}

struct RecoveryPhraseChallengeSlot: Codable {
    let position: Int
    let expectedWordLength: Int
}

private struct RecoveryPhraseNativeResponse: Encodable {
    let status: String
    let confirmedWords: [RecoveryPhraseConfirmedWord]?
    let errorCode: String?
}

struct RecoveryPhraseConfirmedWord: Encodable {
    let position: Int
    let word: String
}

public typealias RecoveryCeremonyLifecycleCallback = @convention(c) (
    UnsafeRawPointer?,
    UInt64,
    UInt32
) -> Void

@_cdecl("facets_native_recovery_phrase_begin_lifecycle_observation")
public func facets_native_recovery_phrase_begin_lifecycle_observation(
    _ ceremonyID: UInt64,
    _ context: UnsafeRawPointer?,
    _ callback: RecoveryCeremonyLifecycleCallback?
) -> UInt8 {
    let install = { @MainActor in
        RecoveryCeremonyLifecycleMonitorRegistry.shared.insert(id: ceremonyID) { reason in
            callback?(context, ceremonyID, recoveryPhraseCancellationReasonCode(reason))
            RecoveryPhraseControllerRegistry.shared.cancel(ceremonyID, reason: reason)
        }
    }
    if Thread.isMainThread {
        return MainActor.assumeIsolated { install() ? 1 : 0 }
    }
    return DispatchQueue.main.sync {
        MainActor.assumeIsolated { install() ? 1 : 0 }
    }
}

@_cdecl("facets_native_recovery_phrase_end_lifecycle_observation")
public func facets_native_recovery_phrase_end_lifecycle_observation(_ ceremonyID: UInt64) {
    let remove = { @MainActor in
        RecoveryCeremonyLifecycleMonitorRegistry.shared.remove(ceremonyID)
    }
    if Thread.isMainThread {
        MainActor.assumeIsolated { remove() }
        return
    }
    DispatchQueue.main.sync {
        MainActor.assumeIsolated { remove() }
    }
}

@_cdecl("facets_native_recovery_phrase_show")
public func facets_native_recovery_phrase_show(
    _ requestJSON: UnsafePointer<CChar>?,
    _ diagnosticCallback: (@convention(c) (UInt32) -> Void)?
) -> UnsafeMutablePointer<CChar>? {
    let response = recoveryPhraseResponseString(
        requestJSON,
        diagnosticCallback: diagnosticCallback
    )
    return strdup(response)
}

@_cdecl("facets_native_recovery_phrase_restore")
public func facets_native_recovery_phrase_restore(_ requestJSON: UnsafePointer<CChar>?) -> UnsafeMutablePointer<CChar>? {
    let response = recoveryPhraseRestoreResponseString(requestJSON)
    return strdup(response)
}

@_cdecl("facets_native_recovery_phrase_cancel")
public func facets_native_recovery_phrase_cancel(_ ceremonyID: UInt64, _ reasonCode: UInt32) {
    let reason = recoveryPhraseCancellationReason(reasonCode)
    cancelRecoveryPhraseCeremony(ceremonyID, reason: reason)
}

@_cdecl("facets_native_recovery_phrase_free_string")
public func facets_native_recovery_phrase_free_string(_ response: UnsafeMutablePointer<CChar>?) {
    free(response)
}

private func recoveryPhraseResponseString(
    _ requestJSON: UnsafePointer<CChar>?,
    diagnosticCallback: (@convention(c) (UInt32) -> Void)?
) -> String {
    guard !Thread.isMainThread else {
        return encodeRecoveryPhraseResponse(.failed("native-recovery-window-unavailable"))
    }
    guard let requestJSON else {
        return encodeRecoveryPhraseResponse(.failed("invalid-native-recovery-window-input"))
    }
    var requestData = Data(String(cString: requestJSON).utf8)
    let request: RecoveryPhraseNativeRequest
    do {
        request = try withZeroizedRecoveryPhraseData(&requestData) { data in
            try JSONDecoder().decode(RecoveryPhraseNativeRequest.self, from: data)
        }
    } catch {
        return encodeRecoveryPhraseResponse(.failed("invalid-native-recovery-window-input"))
    }
    guard request.ceremonyId > 0,
          request.words.count == recoveryPhraseWordCount,
          request.challengeSlots.map(\.position) == Array(1...recoveryPhraseWordCount),
          Set(request.validWords).count == 2048 else {
        return encodeRecoveryPhraseResponse(.failed("invalid-native-recovery-window-input"))
    }
    diagnosticCallback?(1)

    let semaphore = DispatchSemaphore(value: 0)
    let responseBox = RecoveryPhraseResponseBox()
    Task { @MainActor in
        guard !responseBox.isFinished else {
            return
        }
        responseBox.performIfActive { diagnosticCallback?(2) }
        var controllerIdentity: ObjectIdentifier?
        let controller = RecoveryPhraseWindowController(
            phraseWords: request.words,
            challengeSlots: request.challengeSlots,
            validWords: Set(request.validWords),
            replacesEarlierPhrase: request.replacesEarlierPhrase
        ) { outcome in
            if responseBox.finish(encodeRecoveryPhraseResponse(outcome)) {
                semaphore.signal()
            }
            if let controllerIdentity {
                Task { @MainActor in
                    RecoveryPhraseControllerRegistry.shared.remove(
                        request.ceremonyId,
                        controllerIdentity: controllerIdentity
                    )
                }
            }
        }
        controllerIdentity = ObjectIdentifier(controller)
        responseBox.performIfActive { diagnosticCallback?(3) }
        guard !responseBox.isFinished else {
            return
        }
        let controllerWasRegistered = RecoveryPhraseControllerRegistry.shared.insert(
            controller,
            id: request.ceremonyId
        )
        guard controllerWasRegistered else {
            if responseBox.finish(encodeRecoveryPhraseResponse(
                .failed("native-recovery-window-unavailable")
            )) {
                semaphore.signal()
            }
            return
        }
        responseBox.performIfActive { diagnosticCallback?(4) }
        controller.show()
        responseBox.performIfActive { diagnosticCallback?(5) }
    }
    let waitResult = semaphore.wait(
        timeout: .now() + .seconds(nativeRecoveryPhraseTimeoutSeconds)
    )
    if waitResult == .timedOut,
       responseBox.finish(encodeRecoveryPhraseResponse(.failed("native-recovery-window-timeout"))) {
        cancelRecoveryPhraseCeremony(
            request.ceremonyId,
            reason: "native-recovery-window-timeout"
        )
    }
    return responseBox.take()
}

private func recoveryPhraseRestoreResponseString(_ requestJSON: UnsafePointer<CChar>?) -> String {
    guard !Thread.isMainThread else {
        return encodeRecoveryPhraseResponse(.failed("native-recovery-window-unavailable"))
    }
    guard let requestJSON else {
        return encodeRecoveryPhraseResponse(.failed("invalid-native-recovery-window-input"))
    }
    var requestData = Data(String(cString: requestJSON).utf8)
    let request: RecoveryPhraseRestoreNativeRequest
    do {
        request = try withZeroizedRecoveryPhraseData(&requestData) { data in
            try JSONDecoder().decode(RecoveryPhraseRestoreNativeRequest.self, from: data)
        }
    } catch {
        return encodeRecoveryPhraseResponse(.failed("invalid-native-recovery-window-input"))
    }
    guard request.ceremonyId > 0,
          request.wordCount == recoveryPhraseWordCount,
          Set(request.validWords).count == 2048 else {
        return encodeRecoveryPhraseResponse(.failed("invalid-native-recovery-window-input"))
    }

    let semaphore = DispatchSemaphore(value: 0)
    let responseBox = RecoveryPhraseResponseBox()
    Task { @MainActor in
        guard !responseBox.isFinished else {
            return
        }
        var controllerIdentity: ObjectIdentifier?
        let controller = RecoveryPhraseRestoreWindowController(
            purpose: request.purpose,
            wordCount: request.wordCount,
            validWords: Set(request.validWords)
        ) { outcome in
            if responseBox.finish(encodeRecoveryPhraseResponse(outcome)) {
                semaphore.signal()
            }
            if let controllerIdentity {
                Task { @MainActor in
                    RecoveryPhraseControllerRegistry.shared.remove(
                        request.ceremonyId,
                        controllerIdentity: controllerIdentity
                    )
                }
            }
        }
        controllerIdentity = ObjectIdentifier(controller)
        guard !responseBox.isFinished else {
            return
        }
        let controllerWasRegistered = RecoveryPhraseControllerRegistry.shared.insert(
            controller,
            id: request.ceremonyId
        )
        guard controllerWasRegistered else {
            if responseBox.finish(encodeRecoveryPhraseResponse(
                .failed("native-recovery-window-unavailable")
            )) {
                semaphore.signal()
            }
            return
        }
        controller.show()
    }
    let waitResult = semaphore.wait(
        timeout: .now() + .seconds(nativeRecoveryPhraseTimeoutSeconds)
    )
    if waitResult == .timedOut,
       responseBox.finish(encodeRecoveryPhraseResponse(.failed("native-recovery-window-timeout"))) {
        cancelRecoveryPhraseCeremony(
            request.ceremonyId,
            reason: "native-recovery-window-timeout"
        )
    }
    return responseBox.take()
}

private func recoveryPhraseCancellationReason(_ reasonCode: UInt32) -> String {
    switch reasonCode {
    case 1:
        return "native-recovery-window-vault-locked"
    case 2:
        return "native-recovery-window-logged-out"
    case 3:
        return "native-recovery-window-quit"
    default:
        return "native-recovery-window-authority-lost"
    }
}

private func recoveryPhraseCancellationReasonCode(_ reason: String) -> UInt32 {
    switch reason {
    case "native-recovery-window-vault-locked":
        return 1
    case "native-recovery-window-logged-out":
        return 2
    case "native-recovery-window-quit":
        return 3
    default:
        return 4
    }
}

private func cancelRecoveryPhraseCeremony(_ ceremonyID: UInt64, reason: String) {
    if Thread.isMainThread {
        MainActor.assumeIsolated {
            RecoveryPhraseControllerRegistry.shared.cancel(ceremonyID, reason: reason)
        }
        return
    }
    DispatchQueue.main.async {
        MainActor.assumeIsolated {
            RecoveryPhraseControllerRegistry.shared.cancel(ceremonyID, reason: reason)
        }
    }
}

private final class RecoveryPhraseResponseBox: @unchecked Sendable {
    private let lock = NSLock()
    private var response = encodeRecoveryPhraseResponse(.failed("native-recovery-window-output-failed"))
    private var finished = false

    var isFinished: Bool {
        lock.lock()
        defer { lock.unlock() }
        return finished
    }

    func finish(_ response: String) -> Bool {
        lock.lock()
        defer { lock.unlock() }
        guard !finished else {
            return false
        }
        finished = true
        self.response = response
        return true
    }

    func performIfActive(_ body: () -> Void) {
        lock.lock()
        defer { lock.unlock() }
        guard !finished else {
            return
        }
        body()
    }

    func take() -> String {
        lock.lock()
        defer { lock.unlock() }
        return response
    }
}

@MainActor
final class RecoveryPhraseCompletionGate {
    private var isFinished = false

    func performOnce(_ completion: () -> Void) {
        guard !isFinished else {
            return
        }
        isFinished = true
        completion()
    }
}

func normalizedRecoveryPhraseWord(_ rawValue: String) -> String {
    rawValue
        .components(separatedBy: .whitespacesAndNewlines)
        .joined()
        .lowercased(with: Locale(identifier: "en_US_POSIX"))
}

func recoveryPhrasePasteWords(_ rawValue: String, expectedCount: Int) -> [String]? {
    let words = rawValue
        .components(separatedBy: .whitespacesAndNewlines)
        .filter { !$0.isEmpty }
        .map(normalizedRecoveryPhraseWord)
    return words.count == expectedCount ? words : nil
}

func isCompleteRecoveryPhrase(_ words: [String]) -> Bool {
    words.count == recoveryPhraseWordCount && words.allSatisfy { !$0.isEmpty }
}

@MainActor
final class RecoveryPhrasePDFPageView: NSView {
    private let words: [String]

    init(words: [String]) {
        self.words = words
        super.init(frame: NSRect(x: 0, y: 0, width: 612, height: 792))
    }

    required init?(coder: NSCoder) {
        nil
    }

    override var isFlipped: Bool {
        true
    }

    override func draw(_ dirtyRect: NSRect) {
        super.draw(dirtyRect)
        FacetsRecoveryPhraseStyle.background.setFill()
        bounds.fill()

        let titleAttributes: [NSAttributedString.Key: Any] = [
            .font: FacetsRecoveryPhraseStyle.headingFont(size: 32),
            .foregroundColor: FacetsRecoveryPhraseStyle.text,
        ]
        let bodyAttributes: [NSAttributedString.Key: Any] = [
            .font: FacetsRecoveryPhraseStyle.bodyFont(size: 14),
            .foregroundColor: FacetsRecoveryPhraseStyle.secondaryText,
        ]
        let wordAttributes: [NSAttributedString.Key: Any] = [
            .font: FacetsRecoveryPhraseStyle.bodyFont(size: 16, weight: .bold),
            .foregroundColor: FacetsRecoveryPhraseStyle.text,
        ]

        NSAttributedString(
            string: "Facets recovery phrase",
            attributes: titleAttributes
        ).draw(at: NSPoint(x: FacetsRecoveryPhraseStyle.pageInset, y: 52))
        NSAttributedString(
            string: recoveryPhrasePDFWarning,
            attributes: bodyAttributes
        ).draw(in: NSRect(
            x: FacetsRecoveryPhraseStyle.pageInset,
            y: 108,
            width: bounds.width - FacetsRecoveryPhraseStyle.pageInset * 2,
            height: 28
        ))

        for (index, word) in words.enumerated() {
            let column = index % 3
            let row = index / 3
            let origin = NSPoint(
                x: FacetsRecoveryPhraseStyle.pageInset + CGFloat(column) * 172,
                y: 178 + CGFloat(row) * 64
            )
            NSAttributedString(
                string: "\(index + 1). \(word)",
                attributes: wordAttributes
            ).draw(at: origin)
        }
    }
}

@MainActor
func recoveryPhrasePDFDocument(words: [String]) -> PDFDocument? {
    guard isCompleteRecoveryPhrase(words) else {
        return nil
    }
    let pageView = RecoveryPhrasePDFPageView(words: words)
    let pageData = pageView.dataWithPDF(inside: pageView.bounds)
    guard let document = PDFDocument(data: pageData), document.pageCount == 1 else {
        return nil
    }
    document.documentAttributes = [
        PDFDocumentAttribute.titleAttribute: "Facets recovery phrase",
        PDFDocumentAttribute.creatorAttribute: "Facets",
    ]
    return document
}

@MainActor
func hardenRecoveryPhraseFieldEditor(_ editor: NSTextView) {
    editor.enabledTextCheckingTypes = 0
    editor.isContinuousSpellCheckingEnabled = false
    editor.isGrammarCheckingEnabled = false
    editor.isAutomaticTextReplacementEnabled = false
    editor.isAutomaticSpellingCorrectionEnabled = false
    editor.isAutomaticQuoteSubstitutionEnabled = false
    editor.isAutomaticDashSubstitutionEnabled = false
    editor.isAutomaticTextCompletionEnabled = false
    editor.isAutomaticLinkDetectionEnabled = false
    editor.isAutomaticDataDetectionEnabled = false
    editor.smartInsertDeleteEnabled = false
}

let recoveryPhraseWordCount = 24
private let recoveryPhraseWordColumns = 4
private let recoveryPhraseWordColumnWidth: CGFloat = 164
private let recoveryPhraseWordRowHeight: CGFloat = 36
private let recoveryPhraseWordLeft: CGFloat = 48
private let recoveryPhraseWordAreaTop: CGFloat = 368

func recoveryPhraseWordFrame(at index: Int) -> NSRect {
    let column = index % recoveryPhraseWordColumns
    let row = index / recoveryPhraseWordColumns
    return NSRect(
        x: recoveryPhraseWordLeft + CGFloat(column) * recoveryPhraseWordColumnWidth,
        y: recoveryPhraseWordAreaTop - CGFloat(row) * recoveryPhraseWordRowHeight,
        width: 150,
        height: recoveryPhraseWordRowHeight
    )
}

@MainActor
func exposeRecoveryPhraseWord(
    _ label: NSTextField,
    position: Int,
    wordCount: Int,
    word: String
) {
    label.stringValue = "\(position). \(word)"
    label.setAccessibilityElement(true)
    label.setAccessibilityRole(.staticText)
    label.setAccessibilityLabel("Word \(position) of \(wordCount): \(word)")
    label.setAccessibilityHelp("Recovery phrase word.")
    label.isHidden = false
}

@MainActor
func clearRecoveryPhraseWord(_ label: NSTextField, position: Int) {
    label.stringValue = ""
    label.setAccessibilityLabel("Recovery phrase word \(position) cleared")
    label.setAccessibilityHelp("Recovery phrase word has been cleared.")
    label.setAccessibilityElement(false)
    label.isHidden = true
}

@MainActor
final class RecoveryPhraseWordField: NSSecureTextField, NSTextFieldDelegate {
    let position: Int
    let wordCount: Int
    private let validWords: Set<String>
    private var expectedWord: String?
    private let validationLabel: NSTextField
    var onUpdate: (() -> Void)?
    var onPhrasePaste: (([String]) -> Void)?
    var onConfirmRequested: (() -> Void)?
    var focusAcquisitionIsAuthorized: (() -> Bool)?
    var interactionIsAuthorized: (() -> Bool)?
    var onAuthorityDenied: (() -> Void)?

    var normalizedWord: String {
        stringValue
    }

    var isWordlistValid: Bool {
        validWords.contains(normalizedWord)
    }

    var isReadyForSubmission: Bool {
        guard isWordlistValid else {
            return false
        }
        return expectedWord.map { $0 == normalizedWord } ?? true
    }

    init(
        position: Int,
        wordCount: Int,
        validWords: Set<String>,
        expectedWord: String?,
        validationLabel: NSTextField
    ) {
        self.position = position
        self.wordCount = wordCount
        self.validWords = validWords
        self.expectedWord = expectedWord.map(normalizedRecoveryPhraseWord)
        self.validationLabel = validationLabel
        super.init(frame: .zero)
        delegate = self
        isAutomaticTextCompletionEnabled = false
        placeholderString = "Word \(position)"
        font = FacetsRecoveryPhraseStyle.bodyFont(size: FacetsRecoveryPhraseStyle.fieldSize)
        textColor = FacetsRecoveryPhraseStyle.text
        backgroundColor = FacetsRecoveryPhraseStyle.fieldBackground
        isBezeled = false
        drawsBackground = true
        focusRingType = .default
        wantsLayer = true
        layer?.borderColor = FacetsRecoveryPhraseStyle.fieldBorder.cgColor
        layer?.borderWidth = 1
        layer?.cornerRadius = FacetsRecoveryPhraseStyle.controlCornerRadius
        setAccessibilityLabel("Word \(position) of \(wordCount)")
        validationLabel.textColor = FacetsRecoveryPhraseStyle.danger
        validationLabel.font = FacetsRecoveryPhraseStyle.bodyFont(
            size: FacetsRecoveryPhraseStyle.labelSize
        )
        validationLabel.setAccessibilityLabel("Word \(position) of \(wordCount) validation")
        updateValidationPresentation()
    }

    required init?(coder: NSCoder) {
        nil
    }

    func control(_ control: NSControl, textShouldBeginEditing fieldEditor: NSText) -> Bool {
        guard focusAcquisitionIsAuthorized?() == true else {
            clearSensitiveValue()
            onAuthorityDenied?()
            return false
        }
        return true
    }

    func controlTextDidBeginEditing(_ notification: Notification) {
        guard authorizeInteraction() else {
            return
        }
        if let editor = currentEditor() as? NSTextView {
            hardenRecoveryPhraseFieldEditor(editor)
        }
        synchronizeDisplayedValue(from: currentEditor()?.string ?? stringValue)
    }

    func controlTextDidChange(_ notification: Notification) {
        guard authorizeInteraction() else {
            return
        }
        if let editor = currentEditor() as? NSTextView {
            hardenRecoveryPhraseFieldEditor(editor)
            synchronizeDisplayedValue(from: editor.string)
        } else {
            synchronizeDisplayedValue(from: stringValue)
        }
    }

    func control(
        _ control: NSControl,
        textView: NSTextView,
        doCommandBy commandSelector: Selector
    ) -> Bool {
        guard authorizeInteraction() else {
            return true
        }
        hardenRecoveryPhraseFieldEditor(textView)
        if commandSelector == #selector(NSText.paste(_:)),
           let pasted = NSPasteboard.general.string(forType: .string),
           handlePhrasePaste(pasted) {
            return true
        }
        if commandSelector == #selector(NSResponder.insertNewline(_:)) {
            onConfirmRequested?()
            return true
        }
        return false
    }

    func applyRawValue(_ rawValue: String) {
        synchronizeDisplayedValue(from: rawValue)
    }

    func handlePhrasePaste(_ rawValue: String) -> Bool {
        guard let onPhrasePaste,
              let words = recoveryPhrasePasteWords(rawValue, expectedCount: wordCount) else {
            return false
        }
        onPhrasePaste(words)
        return true
    }

    func clearSensitiveValue() {
        stringValue = ""
        currentEditor()?.string = ""
        setAccessibilityValue("")
        setAccessibilityHelp("Recovery phrase word \(position) has been cleared.")
        validationLabel.stringValue = ""
        expectedWord = nil
    }

    func replaceExpectedWord(_ word: String?) {
        expectedWord = word.map(normalizedRecoveryPhraseWord)
        updateValidationPresentation()
    }

    func clearSensitiveCallbacks() {
        onUpdate = nil
        onPhrasePaste = nil
        onConfirmRequested = nil
        focusAcquisitionIsAuthorized = nil
        interactionIsAuthorized = nil
        onAuthorityDenied = nil
    }

    private func authorizeInteraction() -> Bool {
        guard interactionIsAuthorized?() == true else {
            clearSensitiveValue()
            onAuthorityDenied?()
            return false
        }
        return true
    }

    var validationMessage: String {
        if normalizedWord.isEmpty {
            return "Enter word \(position)."
        }
        if expectedWord != nil && !isReadyForSubmission {
            return "Word \(position) doesn't match. Check what you wrote down and try again."
        }
        if !isWordlistValid {
            return "Word \(position) doesn't look right. Check what you wrote down and try again."
        }
        return ""
    }

    func showValidationFeedback() {
        let message = validationMessage
        validationLabel.stringValue = message
        setAccessibilityHelp(message.isEmpty ? "Word \(position) of \(wordCount)." : message)
    }

    func clearValidationFeedback() {
        validationLabel.stringValue = ""
        setAccessibilityHelp("Word \(position) of \(wordCount).")
    }

    private func synchronizeDisplayedValue(from rawValue: String) {
        let normalized = normalizedRecoveryPhraseWord(rawValue)
        stringValue = normalized
        if let editor = currentEditor() as? NSTextView, editor.string != normalized {
            let insertionPoint = min(editor.selectedRange.location, normalized.utf16.count)
            editor.string = normalized
            editor.setSelectedRange(NSRange(location: insertionPoint, length: 0))
        }
        updateValidationPresentation()
        onUpdate?()
    }

    private func updateValidationPresentation() {
        setAccessibilityValue(normalizedWord)
        clearValidationFeedback()
    }
}

@MainActor
func confirmedRecoveryPhraseWords(
    from fields: [RecoveryPhraseWordField],
    expectedCount: Int
) -> [RecoveryPhraseConfirmedWord]? {
    guard fields.count == expectedCount,
          fields.enumerated().allSatisfy({ index, field in
              field.position == index + 1 && field.isReadyForSubmission
          }) else {
        return nil
    }
    return fields.map {
        RecoveryPhraseConfirmedWord(position: $0.position, word: $0.normalizedWord)
    }
}

@MainActor
protocol RecoveryPhraseCeremonyController: AnyObject {
    func cancel(reason: String)
}

@MainActor
final class RecoveryPhraseControllerRegistry {
    static let shared = RecoveryPhraseControllerRegistry()

    private var controllers: [UInt64: RecoveryPhraseCeremonyController] = [:]
    private var pendingCancellationReasons: [UInt64: String] = [:]
    private var highestRetiredCeremonyID: UInt64 = 0

    func insert(_ controller: RecoveryPhraseCeremonyController, id: UInt64) -> Bool {
        if id <= highestRetiredCeremonyID {
            controller.cancel(reason: "native-recovery-window-unavailable")
            return false
        }
        if let reason = pendingCancellationReasons.removeValue(forKey: id) {
            retire(id)
            controller.cancel(reason: reason)
            return false
        }
        guard controllers[id] == nil else {
            controller.cancel(reason: "native-recovery-window-unavailable")
            return false
        }
        controllers[id] = controller
        return true
    }

    func remove(_ id: UInt64, controllerIdentity: ObjectIdentifier) {
        guard let controller = controllers[id],
              ObjectIdentifier(controller) == controllerIdentity else {
            return
        }
        controllers.removeValue(forKey: id)
        retire(id)
    }

    func cancel(_ id: UInt64, reason: String) {
        guard id > highestRetiredCeremonyID else {
            return
        }
        guard let controller = controllers.removeValue(forKey: id) else {
            if pendingCancellationReasons[id] == nil {
                pendingCancellationReasons[id] = reason
            }
            return
        }
        retire(id)
        controller.cancel(reason: reason)
    }

    private func retire(_ id: UInt64) {
        highestRetiredCeremonyID = max(highestRetiredCeremonyID, id)
        pendingCancellationReasons = pendingCancellationReasons.filter {
            $0.key > highestRetiredCeremonyID
        }
    }
}

@MainActor
private final class RecoveryPhraseWindowController: NSObject, NSWindowDelegate,
    RecoveryPhraseCeremonyController
{
    private static let windowWidth: CGFloat = 720
    private static let windowHeight: CGFloat = 560
    private static let confirmationRowHeight: CGFloat = 36
    private static let confirmationAreaTop: CGFloat = 392

    private var phraseWords: [String]
    private let challengeSlots: [RecoveryPhraseChallengeSlot]
    private let validWords: Set<String>
    private let replacesEarlierPhrase: Bool
    private var onFinish: ((RecoveryPhraseWindowOutcome) -> Void)?
    private let completionGate = RecoveryPhraseCompletionGate()
    private let accessGate = RecoveryCeremonySecretAccessGate()
    private let observers = RecoveryCeremonyObserverBag()
    private let activationWaiter = RecoveryCeremonyActivationWaiter()
    private var wordsStepView: NSView?
    private var confirmStepView: NSView?
    private var phraseLabels: [NSTextField] = []
    private var protectedWordPanel: RecoveryPhraseCaptureProtectedWordPanel?
    private var confirmationFields: [RecoveryPhraseWordField] = []
    private var confirmErrorLabel: NSTextField?
    private var exportButton: NSButton?
    private var readyButton: NSButton?
    private var confirmButton: NSButton?
    private var actionButtons: [NSButton] = []
    private var exportPanel: NSSavePanel?
    private var window: RecoveryCeremonyWindow?
    private var secretsAreExposed = false
    private var isConfirming = false
    private var isPresentingSanitizedSheet = false

    init(
        phraseWords: [String],
        challengeSlots: [RecoveryPhraseChallengeSlot],
        validWords: Set<String>,
        replacesEarlierPhrase: Bool,
        onFinish: @escaping (RecoveryPhraseWindowOutcome) -> Void
    ) {
        self.phraseWords = phraseWords
        self.challengeSlots = challengeSlots
        self.validWords = validWords
        self.replacesEarlierPhrase = replacesEarlierPhrase
        self.onFinish = onFinish
        super.init()
    }

    func show() {
        guard isCompleteRecoveryPhrase(phraseWords),
              challengeSlots.map(\.position) == Array(1...recoveryPhraseWordCount),
              phraseWords.allSatisfy({ validWords.contains($0) }) else {
            finish(.failed("invalid-native-recovery-window-input"))
            return
        }

        FacetsRecoveryPhraseStyle.registerBundledFonts()
        let window = buildWindow()
        self.window = window
        installLifecycleObservers(window)
        NSApp.setActivationPolicy(.regular)
        NSApp.activate(ignoringOtherApps: true)
        window.makeKeyAndOrderFront(nil)
        DispatchQueue.main.async { [weak self] in
            self?.awaitActivationAndAuthorizePresentation()
        }
    }

    func windowWillClose(_ notification: Notification) {
        finish(.dismissed)
    }

    func windowDidResignKey(_ notification: Notification) {
        guard secretsAreExposed, !isPresentingSanitizedSheet else {
            return
        }
        finish(.failed("native-recovery-window-focus-denied"))
    }

    func windowDidUpdate(_ notification: Notification) {
        guard secretsAreExposed else {
            return
        }
        _ = requireWindowAuthority()
    }

    @objc private func beginConfirmationStep(_ sender: Any?) {
        guard requireWindowAuthority() else {
            return
        }
        showConfirmStep()
    }

    @objc private func returnToWordsStep(_ sender: Any?) {
        guard requireWindowAuthority() else {
            return
        }
        showWordsStep()
    }

    @objc private func confirmRecoveryPhrase(_ sender: Any?) {
        guard requireWindowAuthority() else {
            return
        }
        guard let confirmedWords = confirmedRecoveryPhraseWords(
            from: confirmationFields,
            expectedCount: phraseWords.count
        ) else {
            focusFirstInvalidConfirmationField()
            return
        }
        finish(.confirmed(confirmedWords))
    }

    @objc private func dismissRecoveryPhrase(_ sender: Any?) {
        finish(.dismissed)
    }

    @objc private func exportRecoveryPhrasePDF(_ sender: Any?) {
        guard exportPanel == nil,
              isCompleteRecoveryPhrase(phraseWords),
              let window,
              requireWindowAuthority()
        else {
            return
        }

        sanitizeForSheet()
        let panel = NSSavePanel()
        panel.title = "Export recovery phrase"
        panel.prompt = "Export"
        panel.nameFieldStringValue = "Facets Recovery Phrase.pdf"
        panel.allowedContentTypes = [.pdf]
        panel.allowsOtherFileTypes = false
        panel.canCreateDirectories = true
        exportPanel = panel
        panel.beginSheetModal(for: window) { [weak self] response in
            guard let self else {
                return
            }
            self.exportPanel = nil
            guard response == .OK,
                  isCompleteRecoveryPhrase(self.phraseWords),
                  let destination = panel.url
            else {
                self.resumeAfterSanitizedSheet()
                return
            }
            guard let document = recoveryPhrasePDFDocument(words: self.phraseWords),
                  document.write(to: destination),
                  let attributes = try? FileManager.default.attributesOfItem(atPath: destination.path),
                  let fileSize = attributes[.size] as? NSNumber,
                  fileSize.intValue > 0
            else {
                self.presentPDFExportFailure()
                return
            }
            let confirmedWords = self.phraseWords.enumerated().map { index, word in
                RecoveryPhraseConfirmedWord(position: index + 1, word: word)
            }
            self.finish(.confirmed(confirmedWords))
        }
    }

    private func finish(_ outcome: RecoveryPhraseWindowOutcome) {
        completionGate.performOnce {
            let completion = onFinish
            onFinish = nil
            clearSensitiveState()
            completion?(outcome)
        }
    }

    func cancel(reason: String) {
        finish(.failed(reason))
    }

    private func clearSensitiveState() {
        activationWaiter.cancel()
        observers.removeAll()
        accessGate.revoke()
        exportPanel?.cancel(nil)
        exportPanel = nil
        secretsAreExposed = false
        isConfirming = false
        isPresentingSanitizedSheet = false
        phraseWords = phraseWords.map { _ in "" }
        protectedWordPanel?.clear()
        protectedWordPanel = nil
        for (index, label) in phraseLabels.enumerated() {
            clearRecoveryPhraseWord(label, position: index + 1)
        }
        for field in confirmationFields {
            field.clearSensitiveValue()
            field.clearSensitiveCallbacks()
            field.isEditable = false
        }
        clearRecoveryCeremonyButtonCallbacks(actionButtons)
        actionButtons.removeAll()
        confirmationFields.removeAll()
        phraseLabels.removeAll()
        confirmErrorLabel?.stringValue = ""
        confirmErrorLabel = nil
        wordsStepView = nil
        confirmStepView = nil
        exportButton = nil
        readyButton = nil
        confirmButton = nil
        window?.firstResponderTransitionIsAuthorized = nil
        window?.delegate = nil
        window?.orderOut(nil)
        window?.contentView = nil
        window = nil
    }

    private func presentPDFExportFailure() {
        guard let window else {
            return
        }
        let alert = NSAlert()
        alert.alertStyle = .warning
        alert.messageText = "The recovery phrase PDF could not be exported."
        alert.informativeText = "Choose another location and try again."
        alert.beginSheetModal(for: window) { [weak self] _ in
            self?.resumeAfterSanitizedSheet()
        }
    }

    private func buildWindow() -> RecoveryCeremonyWindow {
        let bounds = NSRect(x: 0, y: 0, width: Self.windowWidth, height: Self.windowHeight)
        let window = makeRecoveryCeremonyWindow(
            contentRect: bounds,
            styleMask: [.titled, .closable]
        )
        window.title = "Your recovery phrase"
        window.sharingType = .none
        window.isReleasedWhenClosed = false
        window.delegate = self
        window.center()

        let content = NSView(frame: bounds)
        FacetsRecoveryPhraseStyle.styleContentView(content)
        content.setAccessibilityLabel("Recovery phrase")
        content.setAccessibilityHelp(
            "A native macOS window. Write down your 24 recovery phrase words, then confirm them."
        )
        window.contentView = content

        let wordsStep = NSView(frame: bounds)
        FacetsRecoveryPhraseStyle.styleContentView(wordsStep)
        content.addSubview(wordsStep)
        wordsStepView = wordsStep

        let wordsTitle = NSTextField(labelWithString: "Your recovery phrase")
        wordsTitle.frame = NSRect(x: 24, y: 492, width: 672, height: 44)
        wordsTitle.font = FacetsRecoveryPhraseStyle.headingFont()
        wordsTitle.textColor = FacetsRecoveryPhraseStyle.text
        wordsTitle.setAccessibilityLabel("Your recovery phrase")
        wordsStep.addSubview(wordsTitle)

        let wordsInstructions = NSTextField(
            wrappingLabelWithString: recoveryPhraseRevealInstructions(
                replacesEarlierPhrase: replacesEarlierPhrase
            )
        )
        wordsInstructions.frame = NSRect(x: 24, y: 434, width: 672, height: 48)
        wordsInstructions.font = FacetsRecoveryPhraseStyle.bodyFont()
        wordsInstructions.textColor = FacetsRecoveryPhraseStyle.secondaryText
        wordsInstructions.setAccessibilityLabel("Recovery phrase instructions")
        wordsStep.addSubview(wordsInstructions)

        let protectedWordPanel = RecoveryPhraseCaptureProtectedWordPanel(
            frame: phraseWords.indices
                .map(recoveryPhraseWordFrame(at:))
                .reduce(NSRect.null) { $0.union($1) },
            background: FacetsRecoveryPhraseStyle.background,
            textColor: FacetsRecoveryPhraseStyle.text
        )
        wordsStep.addSubview(protectedWordPanel)
        self.protectedWordPanel = protectedWordPanel

        for index in phraseWords.indices {
            let label = NSTextField(labelWithString: "")
            label.frame = recoveryPhraseWordFrame(at: index)
            label.font = FacetsRecoveryPhraseStyle.bodyFont(
                size: FacetsRecoveryPhraseStyle.bodySize,
                weight: .bold
            )
            label.textColor = .clear
            clearRecoveryPhraseWord(label, position: index + 1)
            phraseLabels.append(label)
            wordsStep.addSubview(label)
        }

        let exportButton = NSButton(
            title: "Save the PDF and continue — Keep it digital",
            target: self,
            action: #selector(exportRecoveryPhrasePDF(_:))
        )
        exportButton.frame = NSRect(x: 24, y: 140, width: 672, height: 38)
        exportButton.keyEquivalent = "\r"
        exportButton.setAccessibilityLabel("Save the PDF and continue — Keep it digital")
        exportButton.setAccessibilityHelp(
            "Opens a save dialog to save your 24 recovery phrase words as a PDF and finish this step."
        )
        FacetsRecoveryPhraseStyle.stylePrimaryButton(exportButton)
        wordsStep.addSubview(exportButton)
        self.exportButton = exportButton

        let readyButton = NSButton(
            title: "I'm analog, I'll write these words down and enter them on the next screen",
            target: self,
            action: #selector(beginConfirmationStep(_:))
        )
        readyButton.frame = NSRect(x: 24, y: 90, width: 672, height: 38)
        readyButton.setAccessibilityLabel(
            "I'm analog, I'll write these words down and enter them on the next screen"
        )
        FacetsRecoveryPhraseStyle.styleSecondaryButton(readyButton)
        wordsStep.addSubview(readyButton)
        self.readyButton = readyButton

        let wordsDismissButton = NSButton(
            title: "Dismiss",
            target: self,
            action: #selector(dismissRecoveryPhrase(_:))
        )
        wordsDismissButton.frame = NSRect(x: 24, y: 28, width: 92, height: 32)
        wordsDismissButton.keyEquivalent = "\u{1b}"
        wordsDismissButton.setAccessibilityLabel("Dismiss recovery phrase window")
        FacetsRecoveryPhraseStyle.styleSecondaryButton(wordsDismissButton)
        wordsStep.addSubview(wordsDismissButton)

        exportButton.nextKeyView = readyButton
        readyButton.nextKeyView = wordsDismissButton
        wordsDismissButton.nextKeyView = exportButton

        let confirmStep = NSView(frame: bounds)
        FacetsRecoveryPhraseStyle.styleContentView(confirmStep)
        confirmStep.isHidden = true
        content.addSubview(confirmStep)
        confirmStepView = confirmStep

        let confirmTitle = NSTextField(labelWithString: "Confirm your phrase")
        confirmTitle.frame = NSRect(x: 24, y: 492, width: 672, height: 44)
        confirmTitle.font = FacetsRecoveryPhraseStyle.headingFont()
        confirmTitle.textColor = FacetsRecoveryPhraseStyle.text
        confirmTitle.setAccessibilityLabel("Confirm your phrase")
        confirmStep.addSubview(confirmTitle)

        let confirmInstructions = NSTextField(
            wrappingLabelWithString: "Type the 24 words you wrote down in order to confirm you have them."
        )
        confirmInstructions.frame = NSRect(x: 24, y: 448, width: 672, height: 32)
        confirmInstructions.font = FacetsRecoveryPhraseStyle.bodyFont()
        confirmInstructions.textColor = FacetsRecoveryPhraseStyle.secondaryText
        confirmInstructions.setAccessibilityLabel("Recovery phrase confirmation instructions")
        confirmStep.addSubview(confirmInstructions)

        for (index, slot) in challengeSlots.enumerated() {
            let column = index % 3
            let row = index / 3
            let x = 24 + CGFloat(column) * 228
            let y = Self.confirmationAreaTop - CGFloat(row) * Self.confirmationRowHeight
            let label = NSTextField(labelWithString: "Word \(slot.position)")
            label.frame = NSRect(x: x, y: y + 5, width: 68, height: 22)
            label.font = FacetsRecoveryPhraseStyle.bodyFont(size: 13, weight: .bold)
            label.textColor = FacetsRecoveryPhraseStyle.text
            label.setAccessibilityLabel("Word \(slot.position) of \(phraseWords.count) label")
            confirmStep.addSubview(label)

            let validationLabel = NSTextField(labelWithString: "")
            validationLabel.isHidden = true

            let field = RecoveryPhraseWordField(
                position: slot.position,
                wordCount: phraseWords.count,
                validWords: validWords,
                expectedWord: nil,
                validationLabel: validationLabel
            )
            field.frame = NSRect(x: x + 74, y: y, width: 146, height: 30)
            field.isEditable = false
            field.onUpdate = { [weak self] in
                self?.confirmErrorLabel?.stringValue = ""
            }
            field.onPhrasePaste = { [weak self] words in
                self?.distributePastedPhrase(words)
            }
            field.onConfirmRequested = { [weak self] in
                self?.confirmRecoveryPhrase(nil)
            }
            field.focusAcquisitionIsAuthorized = { [weak self] in
                self?.focusAcquisitionIsAuthorized() == true
            }
            field.interactionIsAuthorized = { [weak self, weak field] in
                guard let self, let field else {
                    return false
                }
                return self.secretAccessIsAuthorized(for: field)
            }
            field.onAuthorityDenied = { [weak self] in
                self?.finish(.failed("native-recovery-window-focus-denied"))
            }
            confirmationFields.append(field)
            confirmStep.addSubview(field)
        }

        let confirmErrorLabel = NSTextField(wrappingLabelWithString: "")
        confirmErrorLabel.frame = NSRect(x: 24, y: 78, width: 672, height: 26)
        confirmErrorLabel.font = FacetsRecoveryPhraseStyle.bodyFont(size: 13, weight: .bold)
        confirmErrorLabel.textColor = FacetsRecoveryPhraseStyle.danger
        confirmErrorLabel.setAccessibilityRole(.staticText)
        confirmStep.addSubview(confirmErrorLabel)
        self.confirmErrorLabel = confirmErrorLabel

        let confirmDismissButton = NSButton(
            title: "Dismiss",
            target: self,
            action: #selector(dismissRecoveryPhrase(_:))
        )
        confirmDismissButton.frame = NSRect(x: 24, y: 28, width: 92, height: 34)
        confirmDismissButton.keyEquivalent = "\u{1b}"
        confirmDismissButton.setAccessibilityLabel("Dismiss recovery phrase window")
        FacetsRecoveryPhraseStyle.styleSecondaryButton(confirmDismissButton)
        confirmStep.addSubview(confirmDismissButton)

        let backToWordsButton = NSButton(
            title: "Show the words again",
            target: self,
            action: #selector(returnToWordsStep(_:))
        )
        backToWordsButton.frame = NSRect(x: 288, y: 28, width: 196, height: 34)
        backToWordsButton.setAccessibilityLabel("Show the words again")
        FacetsRecoveryPhraseStyle.styleSecondaryButton(backToWordsButton)
        confirmStep.addSubview(backToWordsButton)

        let confirmButton = NSButton(
            title: "Confirm recovery phrase",
            target: self,
            action: #selector(confirmRecoveryPhrase(_:))
        )
        confirmButton.frame = NSRect(x: 498, y: 28, width: 198, height: 34)
        confirmButton.keyEquivalent = ""
        confirmButton.setAccessibilityLabel("Confirm recovery phrase")
        FacetsRecoveryPhraseStyle.stylePrimaryButton(confirmButton)
        confirmStep.addSubview(confirmButton)
        self.confirmButton = confirmButton

        actionButtons = [
            wordsDismissButton,
            exportButton,
            readyButton,
            confirmDismissButton,
            backToWordsButton,
            confirmButton,
        ]

        for index in confirmationFields.indices {
            let current = confirmationFields[index]
            let next = index + 1 < confirmationFields.count
                ? confirmationFields[index + 1]
                : confirmButton
            current.nextKeyView = next
        }
        confirmButton.nextKeyView = backToWordsButton
        backToWordsButton.nextKeyView = confirmDismissButton
        confirmDismissButton.nextKeyView = confirmationFields.first
        window.initialFirstResponder = exportButton
        window.firstResponderTransitionIsAuthorized = { [weak self] responder in
            guard let self else {
                return false
            }
            guard self.secretsAreExposed else {
                return true
            }
            guard self.isAuthorizedWindowResponder(responder) else {
                self.finish(.failed("native-recovery-window-focus-denied"))
                return false
            }
            return true
        }

        return window
    }

    private func installLifecycleObservers(_ window: NSWindow) {
        observers.observe(
            NotificationCenter.default,
            name: NSWindow.didUpdateNotification,
            object: window
        ) { [weak self] in
            guard let self, self.secretsAreExposed else {
                return
            }
            _ = self.requireWindowAuthority()
        }
    }

    private func awaitActivationAndAuthorizePresentation() {
        guard let window else {
            finish(.failed("native-recovery-window-focus-denied"))
            return
        }
        activationWaiter.wait(
            window: window,
            isReady: { [weak self] in
                guard let self, let window = self.window else {
                    return false
                }
                return NSApp.isActive && window.isKeyWindow
            },
            onReady: { [weak self] in
                self?.authorizeInitialPresentation()
            },
            onTimeout: { [weak self] in
                self?.finish(.failed("native-recovery-window-focus-denied"))
            }
        )
    }

    private func authorizeInitialPresentation() {
        guard let window,
              NSApp.isActive,
              window.isKeyWindow
        else {
            finish(.failed("native-recovery-window-focus-denied"))
            return
        }

        for (field, word) in zip(confirmationFields, phraseWords) {
            field.replaceExpectedWord(word)
        }
        if isConfirming {
            showConfirmStep()
        } else {
            showWordsStep()
        }
        secretsAreExposed = true
    }

    private func showWordsStep() {
        guard let window else {
            return
        }
        isConfirming = false
        for field in confirmationFields {
            field.isEditable = false
        }
        confirmStepView?.isHidden = true
        wordsStepView?.isHidden = false
        window.title = "Your recovery phrase"
        exportButton?.keyEquivalent = "\r"
        confirmButton?.keyEquivalent = ""

        for (index, label) in phraseLabels.enumerated() {
            exposeRecoveryPhraseWord(
                label,
                position: index + 1,
                wordCount: phraseWords.count,
                word: phraseWords[index]
            )
        }
        guard protectedWordPanel?.reveal(phraseLabels) == true else {
            finish(.failed("native-recovery-window-unavailable"))
            return
        }
        if let exportButton {
            _ = window.makeFirstResponder(exportButton)
        }
    }

    private func showConfirmStep() {
        guard let window else {
            return
        }
        isConfirming = true
        protectedWordPanel?.clear()
        for (index, label) in phraseLabels.enumerated() {
            clearRecoveryPhraseWord(label, position: index + 1)
        }
        wordsStepView?.isHidden = true
        confirmStepView?.isHidden = false
        window.title = "Confirm your phrase"
        exportButton?.keyEquivalent = ""
        confirmButton?.keyEquivalent = "\r"
        confirmErrorLabel?.stringValue = ""
        for field in confirmationFields {
            field.clearValidationFeedback()
            field.isEditable = true
        }
        let targetField = confirmationFields.first(where: { $0.normalizedWord.isEmpty })
            ?? confirmationFields.first
        if let targetField {
            _ = window.makeFirstResponder(targetField)
        }
    }

    private func secretAccessIsAuthorized(for field: RecoveryPhraseWordField) -> Bool {
        return accessGate.authorize(
            recoveryCeremonyFocusAuthority(window: window, intendedField: field)
        ) { [weak self] in
            self?.finish(.failed("native-recovery-window-focus-denied"))
        }
    }

    private func focusAcquisitionIsAuthorized() -> Bool {
        NSApp.isActive && window?.isKeyWindow == true
    }

    private func isAuthorizedWindowResponder(_ responder: NSResponder?) -> Bool {
        guard let window else {
            return false
        }
        guard let responder else {
            return true
        }
        if responder === window {
            return true
        }
        if confirmationFields.contains(where: {
            recoveryCeremonyResponder(responder, belongsTo: $0)
        }) {
            return true
        }
        if actionButtons.contains(where: { responder === $0 }) {
            return true
        }
        if let view = responder as? NSView, view.window === window {
            return true
        }
        return false
    }

    private func requireWindowAuthority() -> Bool {
        guard NSApp.isActive,
              let window,
              window.isKeyWindow,
              isAuthorizedWindowResponder(window.firstResponder)
        else {
            finish(.failed("native-recovery-window-focus-denied"))
            return false
        }
        return true
    }

    private func sanitizeForSheet() {
        activationWaiter.cancel()
        isPresentingSanitizedSheet = true
        secretsAreExposed = false
        protectedWordPanel?.clear()
        for (index, label) in phraseLabels.enumerated() {
            clearRecoveryPhraseWord(label, position: index + 1)
        }
        for field in confirmationFields {
            field.isEditable = false
        }
    }

    private func resumeAfterSanitizedSheet() {
        DispatchQueue.main.async { [weak self] in
            guard let self else {
                return
            }
            self.isPresentingSanitizedSheet = false
            self.awaitActivationAndAuthorizePresentation()
        }
    }

    private func distributePastedPhrase(_ words: [String]) {
        guard words.count == confirmationFields.count else {
            return
        }
        confirmErrorLabel?.stringValue = ""
        for (field, word) in zip(confirmationFields, words) {
            field.applyRawValue(word)
        }
    }

    private func focusFirstInvalidConfirmationField() {
        guard let firstInvalid = confirmationFields.first(where: { !$0.isReadyForSubmission })
        else {
            return
        }
        firstInvalid.showValidationFeedback()
        let message = firstInvalid.validationMessage
        confirmErrorLabel?.stringValue = message
        if let window, !message.isEmpty {
            NSAccessibility.post(
                element: window,
                notification: .announcementRequested,
                userInfo: [
                    .announcement: message,
                    .priority: NSAccessibilityPriorityLevel.high.rawValue,
                ]
            )
        }
        _ = window?.makeFirstResponder(firstInvalid)
    }
}

@MainActor
private final class RecoveryPhraseRestoreWindowController: NSObject, NSWindowDelegate,
    RecoveryPhraseCeremonyController
{
    private let purpose: RecoveryPhraseEntryPurpose
    private let wordCount: Int
    private let validWords: Set<String>
    private var onFinish: ((RecoveryPhraseWindowOutcome) -> Void)?
    private let completionGate = RecoveryPhraseCompletionGate()
    private let accessGate = RecoveryCeremonySecretAccessGate()
    private let observers = RecoveryCeremonyObserverBag()
    private let activationWaiter = RecoveryCeremonyActivationWaiter()
    private var wordFields: [RecoveryPhraseWordField] = []
    private var confirmButton: NSButton?
    private var actionButtons: [NSButton] = []
    private var window: RecoveryCeremonyWindow?
    private var isAcceptingSecretInput = false

    init(
        purpose: RecoveryPhraseEntryPurpose,
        wordCount: Int,
        validWords: Set<String>,
        onFinish: @escaping (RecoveryPhraseWindowOutcome) -> Void
    ) {
        self.purpose = purpose
        self.wordCount = wordCount
        self.validWords = validWords
        self.onFinish = onFinish
        super.init()
    }

    func show() {
        guard wordCount == recoveryPhraseWordCount, validWords.count == 2048 else {
            finish(.failed("invalid-native-recovery-window-input"))
            return
        }

        FacetsRecoveryPhraseStyle.registerBundledFonts()
        let window = buildWindow()
        self.window = window
        installLifecycleObservers(window)
        NSApp.setActivationPolicy(.regular)
        NSApp.activate(ignoringOtherApps: true)
        window.makeKeyAndOrderFront(nil)
        DispatchQueue.main.async { [weak self] in
            self?.awaitActivationAndAuthorizeInput()
        }
    }

    func windowWillClose(_ notification: Notification) {
        finish(.dismissed)
    }

    func windowDidResignKey(_ notification: Notification) {
        guard isAcceptingSecretInput else {
            return
        }
        finish(.failed("native-recovery-window-focus-denied"))
    }

    func windowDidUpdate(_ notification: Notification) {
        guard isAcceptingSecretInput else {
            return
        }
        _ = requireWindowAuthority()
    }

    @objc private func confirmRestore(_ sender: Any?) {
        guard requireWindowAuthority() else {
            return
        }
        guard let words = confirmedRecoveryPhraseWords(
            from: wordFields,
            expectedCount: wordCount
        ) else {
            focusFirstInvalidWord()
            return
        }
        finish(.confirmed(words))
    }

    @objc private func dismissRestore(_ sender: Any?) {
        finish(.dismissed)
    }

    private func finish(_ outcome: RecoveryPhraseWindowOutcome) {
        completionGate.performOnce {
            let completion = onFinish
            onFinish = nil
            clearSensitiveState()
            completion?(outcome)
        }
    }

    func cancel(reason: String) {
        finish(.failed(reason))
    }

    private func clearSensitiveState() {
        activationWaiter.cancel()
        observers.removeAll()
        accessGate.revoke()
        isAcceptingSecretInput = false
        for field in wordFields {
            field.clearSensitiveValue()
            field.clearSensitiveCallbacks()
            field.isEditable = false
        }
        clearRecoveryCeremonyButtonCallbacks(actionButtons)
        actionButtons.removeAll()
        wordFields.removeAll()
        confirmButton = nil
        window?.firstResponderTransitionIsAuthorized = nil
        window?.delegate = nil
        window?.orderOut(nil)
        window?.contentView = nil
        window = nil
    }

    private func buildWindow() -> RecoveryCeremonyWindow {
        let copy = purpose.copy
        let rows = Int(ceil(Double(wordCount) / 3.0))
        let windowHeight = CGFloat(max(540, 196 + rows * 56))
        let window = makeRecoveryCeremonyWindow(
            contentRect: NSRect(x: 0, y: 0, width: 640, height: windowHeight),
            styleMask: [.titled, .closable]
        )
        window.title = copy.title
        window.isReleasedWhenClosed = false
        window.delegate = self
        window.center()

        let content = NSView(frame: NSRect(x: 0, y: 0, width: 640, height: windowHeight))
        FacetsRecoveryPhraseStyle.styleContentView(content)
        content.setAccessibilityLabel("Recovery phrase native restore")
        content.setAccessibilityHelp(copy.help)
        window.contentView = content

        let title = NSTextField(labelWithString: copy.title)
        title.frame = NSRect(x: 24, y: windowHeight - 62, width: 592, height: 44)
        title.font = FacetsRecoveryPhraseStyle.headingFont()
        title.textColor = FacetsRecoveryPhraseStyle.text
        title.setAccessibilityLabel(copy.title)
        content.addSubview(title)

        let instructions = NSTextField(
            wrappingLabelWithString: copy.instructions
        )
        instructions.frame = NSRect(x: 24, y: windowHeight - 112, width: 592, height: 44)
        instructions.font = FacetsRecoveryPhraseStyle.bodyFont()
        instructions.textColor = FacetsRecoveryPhraseStyle.secondaryText
        instructions.setAccessibilityLabel("Recovery phrase restore instructions")
        content.addSubview(instructions)

        let fieldTop = windowHeight - 158
        for index in 0..<wordCount {
            let position = index + 1
            let column = index % 3
            let row = index / 3
            let x = 24 + CGFloat(column) * 200
            let y = fieldTop - CGFloat(row) * 56

            let label = NSTextField(labelWithString: "\(position).")
            label.frame = NSRect(x: x, y: y + 5, width: 34, height: 22)
            label.font = FacetsRecoveryPhraseStyle.bodyFont(size: 13, weight: .bold)
            label.textColor = FacetsRecoveryPhraseStyle.text
            label.setAccessibilityLabel("Word \(position) of \(wordCount) label")
            content.addSubview(label)

            let validationLabel = NSTextField(labelWithString: "")
            validationLabel.frame = NSRect(x: x + 38, y: y - 16, width: 150, height: 16)
            content.addSubview(validationLabel)

            let field = RecoveryPhraseWordField(
                position: position,
                wordCount: wordCount,
                validWords: validWords,
                expectedWord: nil,
                validationLabel: validationLabel
            )
            field.frame = NSRect(x: x + 38, y: y, width: 150, height: 30)
            field.isEditable = false
            field.onUpdate = { [weak self] in
                self?.updateConfirmButton()
            }
            field.onPhrasePaste = { [weak self] words in
                self?.distributePastedPhrase(words)
            }
            field.onConfirmRequested = { [weak self] in
                self?.confirmRestore(nil)
            }
            field.focusAcquisitionIsAuthorized = { [weak self] in
                self?.focusAcquisitionIsAuthorized() == true
            }
            field.interactionIsAuthorized = { [weak self, weak field] in
                guard let self, let field else {
                    return false
                }
                return self.secretAccessIsAuthorized(for: field)
            }
            field.onAuthorityDenied = { [weak self] in
                self?.finish(.failed("native-recovery-window-focus-denied"))
            }
            wordFields.append(field)
            content.addSubview(field)
        }

        let dismissButton = NSButton(
            title: "Dismiss",
            target: self,
            action: #selector(dismissRestore(_:))
        )
        dismissButton.frame = NSRect(x: 344, y: 24, width: 88, height: 32)
        dismissButton.keyEquivalent = "\u{1b}"
        dismissButton.setAccessibilityLabel("Dismiss recovery restore window")
        FacetsRecoveryPhraseStyle.styleSecondaryButton(dismissButton)
        content.addSubview(dismissButton)

        let confirmButton = NSButton(
            title: copy.confirm,
            target: self,
            action: #selector(confirmRestore(_:))
        )
        confirmButton.frame = NSRect(x: 446, y: 24, width: 170, height: 32)
        confirmButton.keyEquivalent = "\r"
        confirmButton.setAccessibilityLabel(copy.confirm)
        FacetsRecoveryPhraseStyle.stylePrimaryButton(confirmButton)
        content.addSubview(confirmButton)
        self.confirmButton = confirmButton
        actionButtons = [dismissButton, confirmButton]

        for index in wordFields.indices {
            let current = wordFields[index]
            let next = index + 1 < wordFields.count
                ? wordFields[index + 1]
                : confirmButton
            current.nextKeyView = next
        }
        confirmButton.nextKeyView = dismissButton
        dismissButton.nextKeyView = wordFields.first
        window.initialFirstResponder = wordFields.first
        window.firstResponderTransitionIsAuthorized = { [weak self] responder in
            guard let self else {
                return false
            }
            guard self.isAcceptingSecretInput else {
                return true
            }
            guard self.isAuthorizedWindowResponder(responder) else {
                self.finish(.failed("native-recovery-window-focus-denied"))
                return false
            }
            return true
        }

        return window
    }

    private func installLifecycleObservers(_ window: NSWindow) {
        observers.observe(
            NotificationCenter.default,
            name: NSWindow.didUpdateNotification,
            object: window
        ) { [weak self] in
            guard let self, self.isAcceptingSecretInput else {
                return
            }
            _ = self.requireWindowAuthority()
        }
    }

    private func awaitActivationAndAuthorizeInput() {
        guard let window else {
            finish(.failed("native-recovery-window-focus-denied"))
            return
        }
        activationWaiter.wait(
            window: window,
            isReady: { [weak self] in
                guard let self, let window = self.window else {
                    return false
                }
                return NSApp.isActive && window.isKeyWindow
            },
            onReady: { [weak self] in
                self?.authorizeInitialInput()
            },
            onTimeout: { [weak self] in
                self?.finish(.failed("native-recovery-window-focus-denied"))
            }
        )
    }

    private func authorizeInitialInput() {
        guard let window,
              let firstField = wordFields.first,
              NSApp.isActive,
              window.isKeyWindow
        else {
            finish(.failed("native-recovery-window-focus-denied"))
            return
        }

        for field in wordFields {
            field.isEditable = true
        }
        let acceptedFirstResponder = window.makeFirstResponder(firstField)
        guard acceptedFirstResponder, secretAccessIsAuthorized(for: firstField) else {
            finish(.failed("native-recovery-window-focus-denied"))
            return
        }
        isAcceptingSecretInput = true
    }

    private func secretAccessIsAuthorized(for field: RecoveryPhraseWordField) -> Bool {
        return accessGate.authorize(
            recoveryCeremonyFocusAuthority(window: window, intendedField: field)
        ) { [weak self] in
            self?.finish(.failed("native-recovery-window-focus-denied"))
        }
    }

    private func focusAcquisitionIsAuthorized() -> Bool {
        NSApp.isActive && window?.isKeyWindow == true
    }

    private func isAuthorizedWindowResponder(_ responder: NSResponder?) -> Bool {
        guard let window else {
            return false
        }
        guard let responder else {
            return true
        }
        if responder === window {
            return true
        }
        if wordFields.contains(where: {
            recoveryCeremonyResponder(responder, belongsTo: $0)
        }) {
            return true
        }
        if actionButtons.contains(where: { responder === $0 }) {
            return true
        }
        if let view = responder as? NSView, view.window === window {
            return true
        }
        return false
    }

    private func requireWindowAuthority() -> Bool {
        guard NSApp.isActive,
              let window,
              window.isKeyWindow,
              isAuthorizedWindowResponder(window.firstResponder)
        else {
            finish(.failed("native-recovery-window-focus-denied"))
            return false
        }
        return true
    }

    private func updateConfirmButton() {
        confirmButton?.isEnabled = confirmedRecoveryPhraseWords(
            from: wordFields,
            expectedCount: wordCount
        ) != nil
    }

    private func distributePastedPhrase(_ words: [String]) {
        guard words.count == wordFields.count else {
            return
        }
        for (field, word) in zip(wordFields, words) {
            field.applyRawValue(word)
        }
        updateConfirmButton()
    }

    private func focusFirstInvalidWord() {
        guard let firstInvalid = wordFields.first(where: { !$0.isReadyForSubmission }) else {
            return
        }
        firstInvalid.showValidationFeedback()
        let message = firstInvalid.validationMessage
        if let window, !message.isEmpty {
            NSAccessibility.post(
                element: window,
                notification: .announcementRequested,
                userInfo: [
                    .announcement: message,
                    .priority: NSAccessibilityPriorityLevel.high.rawValue,
                ]
            )
        }
        _ = window?.makeFirstResponder(firstInvalid)
    }
}

private enum RecoveryPhraseWindowOutcome {
    case confirmed([RecoveryPhraseConfirmedWord])
    case dismissed
    case failed(String)
}

func withZeroizedRecoveryPhraseData<Result>(
    _ data: inout Data,
    afterWipe: ((Data) -> Void)? = nil,
    _ body: (Data) throws -> Result
) rethrows -> Result {
    defer {
        data.resetBytes(in: data.startIndex..<data.endIndex)
        afterWipe?(data)
    }
    return try body(data)
}

private func encodeRecoveryPhraseResponse(_ outcome: RecoveryPhraseWindowOutcome) -> String {
    let response: RecoveryPhraseNativeResponse
    switch outcome {
    case .confirmed(let words):
        response = RecoveryPhraseNativeResponse(status: "confirmed", confirmedWords: words, errorCode: nil)
    case .dismissed:
        response = RecoveryPhraseNativeResponse(status: "dismissed", confirmedWords: nil, errorCode: nil)
    case .failed(let code):
        response = RecoveryPhraseNativeResponse(status: "failed", confirmedWords: nil, errorCode: code)
    }

    do {
        var data = try JSONEncoder().encode(response)
        return withZeroizedRecoveryPhraseData(&data) { data in
            String(data: data, encoding: .utf8) ?? #"{"status":"failed","confirmedWords":null,"errorCode":"native-recovery-window-output-failed"}"#
        }
    } catch {
        return #"{"status":"failed","confirmedWords":null,"errorCode":"native-recovery-window-output-failed"}"#
    }
}
