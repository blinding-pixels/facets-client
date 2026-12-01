import AppKit

struct RecoveryCeremonyFocusAuthority: Equatable {
    let applicationIsActive: Bool
    let recoveryWindowIsKey: Bool
    let intendedFieldIsFirstResponder: Bool
}

func recoveryCeremonyAllowsSecretAccess(
    _ authority: RecoveryCeremonyFocusAuthority
) -> Bool {
    authority.applicationIsActive
        && authority.recoveryWindowIsKey
        && authority.intendedFieldIsFirstResponder
}

@MainActor
final class RecoveryCeremonySecretAccessGate {
    private(set) var isAuthorized = false

    func authorize(
        _ authority: RecoveryCeremonyFocusAuthority,
        onDenied: () -> Void
    ) -> Bool {
        guard recoveryCeremonyAllowsSecretAccess(authority) else {
            isAuthorized = false
            onDenied()
            return false
        }
        isAuthorized = true
        return true
    }

    func revoke() {
        isAuthorized = false
    }
}

@MainActor
func recoveryCeremonyFocusAuthority(
    window: NSWindow?,
    intendedField: NSTextField?
) -> RecoveryCeremonyFocusAuthority {
    RecoveryCeremonyFocusAuthority(
        applicationIsActive: NSApp.isActive,
        recoveryWindowIsKey: window?.isKeyWindow == true,
        intendedFieldIsFirstResponder: recoveryCeremonyFieldIsFirstResponder(
            intendedField,
            in: window
        )
    )
}

@MainActor
private func recoveryCeremonyFieldIsFirstResponder(
    _ field: NSTextField?,
    in window: NSWindow?
) -> Bool {
    guard let field, let responder = window?.firstResponder else {
        return false
    }
    return recoveryCeremonyResponder(responder, belongsTo: field)
}

@MainActor
func recoveryCeremonyResponder(
    _ responder: NSResponder?,
    belongsTo field: NSTextField
) -> Bool {
    guard let responder else {
        return false
    }
    if responder === field {
        return true
    }
    guard let editor = responder as? NSTextView,
          let fieldEditor = field.currentEditor() as? NSTextView else {
        return false
    }
    return editor === fieldEditor && editor.delegate === field
}

@MainActor
final class RecoveryCeremonyObserverBag {
    private var registrations: [(NotificationCenter, NSObjectProtocol)] = []

    func observe(
        _ center: NotificationCenter,
        name: Notification.Name,
        object: AnyObject? = nil,
        handler: @escaping @MainActor () -> Void
    ) {
        let token = center.addObserver(
            forName: name,
            object: object,
            queue: .main
        ) { _ in
            MainActor.assumeIsolated {
                handler()
            }
        }
        registrations.append((center, token))
    }

    func observeTerminalAuthorityLoss(
        applicationCenter: NotificationCenter = NotificationCenter.default,
        workspaceCenter: NotificationCenter = NSWorkspace.shared.notificationCenter,
        distributedCenter: NotificationCenter = DistributedNotificationCenter.default(),
        _ handler: @escaping @MainActor (String) -> Void
    ) {
        observe(
            applicationCenter,
            name: NSApplication.didResignActiveNotification,
            object: NSApp
        ) {
            handler("native-recovery-window-authority-lost")
        }
        observe(
            applicationCenter,
            name: NSApplication.willTerminateNotification,
            object: NSApp
        ) {
            handler("native-recovery-window-quit")
        }
        observe(workspaceCenter, name: NSWorkspace.sessionDidResignActiveNotification) {
            handler("native-recovery-window-logged-out")
        }
        observe(workspaceCenter, name: NSWorkspace.willPowerOffNotification) {
            handler("native-recovery-window-logged-out")
        }
        observe(workspaceCenter, name: NSWorkspace.screensDidSleepNotification) {
            handler("native-recovery-window-authority-lost")
        }
        observe(
            distributedCenter,
            name: Notification.Name("com.apple.screenIsLocked")
        ) {
            handler("native-recovery-window-vault-locked")
        }
    }

    func removeAll() {
        for (center, token) in registrations {
            center.removeObserver(token)
        }
        registrations.removeAll()
    }

    deinit {
        for (center, token) in registrations {
            center.removeObserver(token)
        }
    }
}

@MainActor
final class RecoveryCeremonyActivationWaiter {
    private let observers = RecoveryCeremonyObserverBag()
    private var timeoutWorkItem: DispatchWorkItem?
    private var settled = false

    func wait(
        timeout: TimeInterval = 1.5,
        applicationCenter: NotificationCenter = NotificationCenter.default,
        window: NSWindow?,
        isReady: @escaping @MainActor () -> Bool,
        onReady: @escaping @MainActor () -> Void,
        onTimeout: @escaping @MainActor () -> Void
    ) {
        cancel()
        settled = false
        if isReady() {
            settled = true
            onReady()
            return
        }

        let checkReady: @MainActor () -> Void = { [weak self] in
            guard let self, !self.settled else {
                return
            }
            if isReady() {
                self.settled = true
                self.cleanup()
                onReady()
            }
        }

        observers.observe(
            applicationCenter,
            name: NSApplication.didBecomeActiveNotification,
            object: NSApp
        ) { [weak window] in
            window?.makeKeyAndOrderFront(nil)
            checkReady()
        }
        if let window {
            observers.observe(
                applicationCenter,
                name: NSWindow.didBecomeKeyNotification,
                object: window
            ) {
                checkReady()
            }
        }

        let workItem = DispatchWorkItem { [weak self] in
            MainActor.assumeIsolated {
                guard let self, !self.settled else {
                    return
                }
                if isReady() {
                    self.settled = true
                    self.cleanup()
                    onReady()
                    return
                }
                self.settled = true
                self.cleanup()
                onTimeout()
            }
        }
        timeoutWorkItem = workItem
        DispatchQueue.main.asyncAfter(deadline: .now() + timeout, execute: workItem)
    }

    func cancel() {
        settled = true
        cleanup()
    }

    private func cleanup() {
        timeoutWorkItem?.cancel()
        timeoutWorkItem = nil
        observers.removeAll()
    }
}

@MainActor
final class RecoveryCeremonyLifecycleMonitorRegistry {
    static let shared = RecoveryCeremonyLifecycleMonitorRegistry()

    private var monitors: [UInt64: RecoveryCeremonyObserverBag] = [:]

    func insert(
        id: UInt64,
        applicationCenter: NotificationCenter = NotificationCenter.default,
        workspaceCenter: NotificationCenter = NSWorkspace.shared.notificationCenter,
        distributedCenter: NotificationCenter = DistributedNotificationCenter.default(),
        handler: @escaping @MainActor (String) -> Void
    ) -> Bool {
        guard id > 0, monitors[id] == nil else {
            return false
        }
        let monitor = RecoveryCeremonyObserverBag()
        monitor.observeTerminalAuthorityLoss(
            applicationCenter: applicationCenter,
            workspaceCenter: workspaceCenter,
            distributedCenter: distributedCenter,
            handler
        )
        monitors[id] = monitor
        return true
    }

    func remove(_ id: UInt64) {
        monitors.removeValue(forKey: id)?.removeAll()
    }
}

protocol RecoveryWindowPersistenceControlling: AnyObject {
    var isRestorable: Bool { get set }
    var restorationClass: NSWindowRestoration.Type? { get set }
    var identifier: NSUserInterfaceItemIdentifier? { get set }

    func disableSnapshotRestoration()
}

extension NSWindow: RecoveryWindowPersistenceControlling {}

@MainActor
func disableRecoveryWindowPersistence(
    _ window: RecoveryWindowPersistenceControlling
) {
    window.isRestorable = false
    window.restorationClass = nil
    window.identifier = nil
    window.disableSnapshotRestoration()
}

@MainActor
final class RecoveryCeremonyWindow: NSWindow {
    var firstResponderTransitionIsAuthorized: ((NSResponder?) -> Bool)?
    private var authorizedTransitionDepth = 0
    private weak var authorizedTransitionTarget: NSResponder?

    override init(
        contentRect: NSRect,
        styleMask: NSWindow.StyleMask,
        backing: NSWindow.BackingStoreType,
        defer flag: Bool
    ) {
        super.init(
            contentRect: contentRect,
            styleMask: styleMask,
            backing: backing,
            defer: flag
        )
        disableRecoveryWindowPersistence(self)
    }

    required init?(coder: NSCoder) {
        nil
    }

    override func makeFirstResponder(_ responder: NSResponder?) -> Bool {
        if authorizedTransitionDepth > 0 {
            if responder === self {
                return super.makeFirstResponder(responder)
            }
            if let authorizedTransitionTarget,
               let authorizedFieldEditor = fieldEditor(false, for: authorizedTransitionTarget),
               responder === authorizedFieldEditor {
                return super.makeFirstResponder(responder)
            }
        }
        guard firstResponderTransitionIsAuthorized?(responder) != false else {
            return false
        }
        let ownsTransition = authorizedTransitionDepth == 0
        if ownsTransition {
            authorizedTransitionTarget = responder
        }
        authorizedTransitionDepth += 1
        defer {
            authorizedTransitionDepth -= 1
            if ownsTransition {
                authorizedTransitionTarget = nil
            }
        }
        return super.makeFirstResponder(responder)
    }
}

@MainActor
func makeRecoveryCeremonyWindow(
    contentRect: NSRect,
    styleMask: NSWindow.StyleMask
) -> RecoveryCeremonyWindow {
    RecoveryCeremonyWindow(
        contentRect: contentRect,
        styleMask: styleMask,
        backing: .buffered,
        defer: false
    )
}

@MainActor
func clearRecoveryCeremonyButtonCallbacks(_ buttons: [NSButton]) {
    for button in buttons {
        button.target = nil
        button.action = nil
        button.keyEquivalent = ""
        button.isEnabled = false
    }
}
