import AppKit
import Darwin
import Dispatch
import Foundation

private let nativeManualVerificationTimeoutSeconds = 600

private struct ManualVerificationNativeRequest: Decodable {
    let peerDisplayName: String
    let algorithmId: String
    let words: [String]
    let checksumWord: String
    let expiresAtUnixMs: UInt64
}

private struct ManualVerificationNativeResponse: Encodable {
    let status: String
    let errorCode: String?
}

private let nativeManualVerificationCancelledReason = "native-manual-verification-window-cancelled"

@_cdecl("facets_native_manual_verification_show")
public func facets_native_manual_verification_show(
    _ requestJSON: UnsafePointer<CChar>?,
    _ cancelEpoch: UInt64
) -> UnsafeMutablePointer<CChar>? {
    let response = manualVerificationResponseString(requestJSON, cancelEpoch: cancelEpoch)
    return strdup(response)
}

@_cdecl("facets_native_manual_verification_cancel_before")
public func facets_native_manual_verification_cancel_before(_ cancelEpoch: UInt64) {
    let cancelled = ManualVerificationRequests.shared.cancel(before: cancelEpoch)
    guard !cancelled.isEmpty else {
        return
    }
    Task { @MainActor in
        for controllerID in cancelled {
            ManualVerificationControllerRegistry.shared.cancel(
                controllerID,
                reason: nativeManualVerificationCancelledReason
            )
        }
    }
}

private func manualVerificationResponseString(
    _ requestJSON: UnsafePointer<CChar>?,
    cancelEpoch: UInt64
) -> String {
    guard !Thread.isMainThread else {
        return encodeManualVerificationResponse(.failed("native-manual-verification-window-unavailable"))
    }
    guard let requestJSON else {
        return encodeManualVerificationResponse(.failed("invalid-native-manual-verification-input"))
    }
    let requestData = Data(String(cString: requestJSON).utf8)
    let request: ManualVerificationNativeRequest
    do {
        request = try JSONDecoder().decode(ManualVerificationNativeRequest.self, from: requestData)
    } catch {
        return encodeManualVerificationResponse(.failed("invalid-native-manual-verification-input"))
    }
    guard !request.peerDisplayName.isEmpty,
          !request.algorithmId.isEmpty,
          !request.words.isEmpty,
          !request.checksumWord.isEmpty else {
        return encodeManualVerificationResponse(.failed("invalid-native-manual-verification-input"))
    }

    let semaphore = DispatchSemaphore(value: 0)
    let responseBox = ManualVerificationResponseBox()
    let controllerID = UUID()
    guard ManualVerificationRequests.shared.register(
        controllerID,
        cancelEpoch: cancelEpoch,
        responseBox: responseBox,
        semaphore: semaphore
    ) else {
        return encodeManualVerificationResponse(.failed(nativeManualVerificationCancelledReason))
    }
    defer {
        ManualVerificationRequests.shared.remove(controllerID)
    }
    Task { @MainActor in
        guard !responseBox.isFinished else {
            return
        }
        let controller = ManualVerificationWindowController(request: request) { outcome in
            if responseBox.finish(encodeManualVerificationResponse(outcome)) {
                semaphore.signal()
            }
            Task { @MainActor in
                ManualVerificationControllerRegistry.shared.remove(controllerID)
            }
        }
        guard !responseBox.isFinished else {
            return
        }
        ManualVerificationControllerRegistry.shared.insert(controller, id: controllerID)
        controller.show()
    }
    let waitResult = semaphore.wait(
        timeout: .now() + .seconds(nativeManualVerificationTimeoutSeconds)
    )
    if waitResult == .timedOut,
       responseBox.finish(encodeManualVerificationResponse(.failed("native-manual-verification-window-timeout"))) {
        Task { @MainActor in
            ManualVerificationControllerRegistry.shared.cancel(
                controllerID,
                reason: "native-manual-verification-window-timeout"
            )
        }
    }
    return responseBox.take()
}

private final class ManualVerificationRequests: @unchecked Sendable {
    static let shared = ManualVerificationRequests()

    private struct Pending {
        let cancelEpoch: UInt64
        let responseBox: ManualVerificationResponseBox
        let semaphore: DispatchSemaphore
    }

    private let lock = NSLock()
    private var cancelBefore: UInt64 = 0
    private var pending: [UUID: Pending] = [:]

    func register(
        _ controllerID: UUID,
        cancelEpoch: UInt64,
        responseBox: ManualVerificationResponseBox,
        semaphore: DispatchSemaphore
    ) -> Bool {
        lock.lock()
        defer { lock.unlock() }
        guard cancelEpoch >= cancelBefore else {
            return false
        }
        pending[controllerID] = Pending(
            cancelEpoch: cancelEpoch,
            responseBox: responseBox,
            semaphore: semaphore
        )
        return true
    }

    func remove(_ controllerID: UUID) {
        lock.lock()
        defer { lock.unlock() }
        pending.removeValue(forKey: controllerID)
    }

    func cancel(before cancelEpoch: UInt64) -> [UUID] {
        lock.lock()
        defer { lock.unlock() }
        cancelBefore = max(cancelBefore, cancelEpoch)
        let cancelled = pending.filter { $0.value.cancelEpoch < cancelBefore }
        for (controllerID, request) in cancelled {
            pending.removeValue(forKey: controllerID)
            if request.responseBox.finish(
                encodeManualVerificationResponse(.failed(nativeManualVerificationCancelledReason))
            ) {
                request.semaphore.signal()
            }
        }
        return Array(cancelled.keys)
    }
}

private final class ManualVerificationResponseBox: @unchecked Sendable {
    private let lock = NSLock()
    private var response = encodeManualVerificationResponse(.failed("native-manual-verification-window-output-failed"))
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

    func take() -> String {
        lock.lock()
        defer { lock.unlock() }
        return response
    }
}

@MainActor
private final class ManualVerificationControllerRegistry {
    static let shared = ManualVerificationControllerRegistry()

    private var controllers: [UUID: ManualVerificationWindowController] = [:]

    func insert(_ controller: ManualVerificationWindowController, id: UUID) {
        controllers[id] = controller
    }

    func remove(_ id: UUID) {
        controllers.removeValue(forKey: id)
    }

    func cancel(_ id: UUID, reason: String) {
        controllers.removeValue(forKey: id)?.cancel(reason: reason)
    }
}

@MainActor
private final class ManualVerificationWindowController: NSObject, NSWindowDelegate {
    private static let wordColumns = 3
    private static let wordColumnWidth: CGFloat = 156
    private static let wordRowHeight: CGFloat = 31
    private static let wordLeft: CGFloat = 38
    private static let wordAreaTop: CGFloat = 325

    private var words: [String]
    private var checksumWord: String
    private let peerDisplayName: String
    private let expiresAtUnixMs: UInt64
    private let onFinish: (ManualVerificationWindowOutcome) -> Void
    private var wordLabels: [NSTextField] = []
    private var checksumLabel: NSTextField?
    private var didFinish = false
    private var window: NSWindow?

    init(
        request: ManualVerificationNativeRequest,
        onFinish: @escaping (ManualVerificationWindowOutcome) -> Void
    ) {
        self.words = request.words
        self.checksumWord = request.checksumWord
        self.peerDisplayName = request.peerDisplayName
        self.expiresAtUnixMs = request.expiresAtUnixMs
        self.onFinish = onFinish
        super.init()
    }

    func show() {
        guard !words.isEmpty, !checksumWord.isEmpty else {
            finish(.failed("invalid-native-manual-verification-input"))
            return
        }

        let window = buildWindow()
        self.window = window
        NSApp.setActivationPolicy(.regular)
        NSApp.activate(ignoringOtherApps: true)
        window.makeKeyAndOrderFront(nil)
    }

    func windowWillClose(_ notification: Notification) {
        finish(.dismissed)
    }

    @objc private func confirmManualVerification(_ sender: Any?) {
        finish(.confirmed)
    }

    @objc private func dismissManualVerification(_ sender: Any?) {
        finish(.dismissed)
    }

    private func finish(_ outcome: ManualVerificationWindowOutcome) {
        guard !didFinish else {
            return
        }
        didFinish = true
        clearSensitiveState()
        onFinish(outcome)
    }

    func cancel(reason: String) {
        finish(.failed(reason))
    }

    private func clearSensitiveState() {
        words = words.map { _ in "" }
        checksumWord = ""
        for label in wordLabels {
            label.stringValue = ""
            label.setAccessibilityLabel("Verification word cleared")
            label.setAccessibilityValue("")
            label.setAccessibilityHelp("Manual verification word has been cleared.")
        }
        checksumLabel?.stringValue = ""
        checksumLabel?.setAccessibilityLabel("Checksum word cleared")
        checksumLabel?.setAccessibilityValue("")
        wordLabels.removeAll()
        checksumLabel = nil
        window?.delegate = nil
        window?.orderOut(nil)
        window?.contentView = nil
    }

    private func buildWindow() -> NSWindow {
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 560, height: 440),
            styleMask: [.titled, .closable],
            backing: .buffered,
            defer: false
        )
        window.title = "Manual verification"
        window.isReleasedWhenClosed = false
        window.delegate = self
        window.center()

        let content = NSView(frame: NSRect(x: 0, y: 0, width: 560, height: 440))
        content.setAccessibilityLabel("Manual verification native window")
        content.setAccessibilityHelp(
            "A native macOS window. Compare each verification word with the other member."
        )
        window.contentView = content

        let title = NSTextField(labelWithString: "Manual verification")
        title.frame = NSRect(x: 24, y: 394, width: 512, height: 24)
        title.font = NSFont.boldSystemFont(ofSize: 20)
        title.setAccessibilityLabel("Manual verification")
        content.addSubview(title)

        let instructions = NSTextField(
            wrappingLabelWithString: "Compare these words with the other member. The words are shown only in this native window."
        )
        instructions.frame = NSRect(x: 24, y: 352, width: 512, height: 40)
        instructions.setAccessibilityLabel("Manual verification instructions")
        content.addSubview(instructions)

        for (index, word) in words.enumerated() {
            let label = NSTextField(labelWithString: "\(index + 1). \(word)")
            label.frame = wordFrame(at: index)
            label.setAccessibilityLabel("Verification word \(index + 1)")
            label.setAccessibilityValue(word)
            label.setAccessibilityHelp("Manual verification word.")
            wordLabels.append(label)
            content.addSubview(label)
        }

        let checksum = NSTextField(labelWithString: "Checksum \(checksumWord)")
        checksum.frame = NSRect(x: 38, y: 106, width: 484, height: 24)
        checksum.font = NSFont.boldSystemFont(ofSize: 13)
        checksum.setAccessibilityLabel("Checksum word")
        checksum.setAccessibilityValue(checksumWord)
        checksum.setAccessibilityHelp("Manual verification checksum word.")
        checksumLabel = checksum
        content.addSubview(checksum)

        let peer = NSTextField(labelWithString: "Verifying with \(peerDisplayName)")
        peer.frame = NSRect(x: 24, y: 132, width: 512, height: 18)
        peer.textColor = .secondaryLabelColor
        peer.setAccessibilityLabel("Verifying with")
        peer.setAccessibilityValue(peerDisplayName)
        content.addSubview(peer)

        let dismissButton = NSButton(
            title: "Dismiss",
            target: self,
            action: #selector(dismissManualVerification(_:))
        )
        dismissButton.frame = NSRect(x: 240, y: 24, width: 88, height: 32)
        dismissButton.keyEquivalent = "\u{1b}"
        dismissButton.setAccessibilityLabel("Dismiss manual verification window")
        content.addSubview(dismissButton)

        let confirmButton = NSButton(
            title: "Words match",
            target: self,
            action: #selector(confirmManualVerification(_:))
        )
        confirmButton.frame = NSRect(x: 342, y: 24, width: 194, height: 32)
        confirmButton.keyEquivalent = "\r"
        confirmButton.setAccessibilityLabel("Manual verification words match")
        content.addSubview(confirmButton)

        confirmButton.nextKeyView = dismissButton
        dismissButton.nextKeyView = confirmButton
        window.initialFirstResponder = confirmButton

        _ = expiresAtUnixMs

        return window
    }

    private func wordFrame(at index: Int) -> NSRect {
        let column = index % Self.wordColumns
        let row = index / Self.wordColumns
        return NSRect(
            x: Self.wordLeft + CGFloat(column) * Self.wordColumnWidth,
            y: Self.wordAreaTop - CGFloat(row) * Self.wordRowHeight,
            width: 148,
            height: Self.wordRowHeight
        )
    }
}

private enum ManualVerificationWindowOutcome {
    case confirmed
    case dismissed
    case failed(String)
}

private func encodeManualVerificationResponse(_ outcome: ManualVerificationWindowOutcome) -> String {
    let response: ManualVerificationNativeResponse
    switch outcome {
    case .confirmed:
        response = ManualVerificationNativeResponse(status: "confirmed", errorCode: nil)
    case .dismissed:
        response = ManualVerificationNativeResponse(status: "dismissed", errorCode: nil)
    case .failed(let code):
        response = ManualVerificationNativeResponse(status: "failed", errorCode: code)
    }
    guard let data = try? JSONEncoder().encode(response),
          let json = String(data: data, encoding: .utf8) else {
        return "{\"status\":\"failed\",\"errorCode\":\"invalid-native-manual-verification-output\"}"
    }
    return json
}
