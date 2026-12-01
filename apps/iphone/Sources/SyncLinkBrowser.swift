import AuthenticationServices
import UIKit

final class SyncLinkBrowser: NSObject, ASWebAuthenticationPresentationContextProviding {
    static let shared = SyncLinkBrowser()
    private var current: ASWebAuthenticationSession?
    private var onClose: [@MainActor () -> Void] = []

    @MainActor func open(_ url: URL, returningTo address: URL, received: @escaping (URL) -> Void, closed: @escaping () -> Void) {
        let callback: ASWebAuthenticationSession.Callback = address.scheme == "https"
            ? .https(host: address.host ?? "", path: address.path) : .customScheme(address.scheme ?? "")
        let session = ASWebAuthenticationSession(url: url, callback: callback) { callback, _ in
            Task { @MainActor in
                self.current = nil
                if let callback { received(callback) } else { closed() }
                let waiting = self.onClose
                self.onClose = []
                guard !waiting.isEmpty else { return }
                let finish = { waiting.forEach { $0() } }
                if let coordinator = PhoneApp.keyWindow?.rootViewController?.transitionCoordinator {
                    coordinator.animate(alongsideTransition: nil) { _ in finish() }
                } else {
                    DispatchQueue.main.async(execute: finish)
                }
            }
        }
        session.presentationContextProvider = self
        current = session
        session.start()
    }

    @MainActor func afterDismissal(_ work: @escaping @MainActor () -> Void) {
        if current == nil { work() } else { onClose.append(work) }
    }

    func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        PhoneApp.keyWindow ?? ASPresentationAnchor()
    }
}
