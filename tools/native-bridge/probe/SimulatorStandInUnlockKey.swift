import CryptoKit
import Foundation
import LocalAuthentication

final class SimulatorStandInUnlockKey: NativePlatformUnlockKey, @unchecked Sendable {
    private let directory: URL
    private let asksIOS: Bool
    private let lock = NSLock()
    private var cancelBefore: UInt64 = 0

    init(directory: String, asksIOS: Bool = true) {
        self.asksIOS = asksIOS
        self.directory = URL(fileURLWithPath: directory).deletingLastPathComponent().appendingPathComponent("probe-stand-in-keys")
        try? FileManager.default.createDirectory(at: self.directory, withIntermediateDirectories: true)
    }

    func perform(operation: PlatformUnlockOperation, requestJson: String, cancelEpoch: UInt64) -> UInt64 {
        guard var response = answer(operation: operation, requestJson: requestJson, cancelEpoch: cancelEpoch),
              let copy = malloc(response.count + 1)?.assumingMemoryBound(to: CChar.self) else {
            return 0
        }
        defer { response.resetBytes(in: 0..<response.count) }
        response.withUnsafeBytes { bytes in
            _ = memcpy(copy, bytes.baseAddress!, bytes.count)
        }
        copy[response.count] = 0
        return UInt64(UInt(bitPattern: copy))
    }

    func release(response: UInt64) {
        free(UnsafeMutableRawPointer(bitPattern: UInt(response)))
    }

    private func answer(operation: PlatformUnlockOperation, requestJson: String, cancelEpoch: UInt64) -> Data? {
        lock.lock()
        let cancelled = cancelEpoch < cancelBefore
        lock.unlock()
        if cancelled {
            return failure("authorization-error", "facets.platform-unlock-key", 3)
        }
        let request = (try? JSONSerialization.jsonObject(with: Data(requestJson.utf8))) as? [String: String] ?? [:]
        switch operation {
        case .create:
            guard let keyId = request["keyId"] else { return failure("request-decode-failed", "native-error-decode-key-missing", 0) }
            let key = P256.KeyAgreement.PrivateKey()
            try? key.rawRepresentation.write(to: file(keyId), options: .completeFileProtection)
            return ok(["keyId": keyId, "publicKeyBase64": key.publicKey.x963Representation.base64EncodedString()])
        case .unwrap, .signChallenge:
            let peerField = operation == .unwrap ? "peerPublicKeyBase64" : "challengeBase64"
            guard let keyId = request["keyId"], let peerBase64 = request[peerField], let reason = request["reason"] else {
                return failure("request-decode-failed", "native-error-decode-key-missing", 0)
            }
            guard let raw = try? Data(contentsOf: file(keyId)), let key = try? P256.KeyAgreement.PrivateKey(rawRepresentation: raw) else {
                return failure("key-not-found", "native-error-os-item-not-found", -25300)
            }
            if let refusal = confirmUserPresence(reason) {
                return refusal
            }
            guard let peerBytes = Data(base64Encoded: peerBase64), let peer = try? P256.KeyAgreement.PublicKey(x963Representation: peerBytes),
                  let shared = try? key.sharedSecretFromKeyAgreement(with: peer) else {
                return failure("peer-key-import-failed", "native-error-domain-unknown", 6)
            }
            let secret = shared.withUnsafeBytes { Data($0) }.base64EncodedString()
            return operation == .unwrap
                ? ok(["keyId": keyId, "peerPublicKeyBase64": peerBase64, "sharedSecretBase64": secret])
                : ok(["keyId": keyId, "challengeBase64": peerBase64, "signatureBase64": secret])
        case .discardAll:
            try? FileManager.default.removeItem(at: directory)
            return ok(["discarded": true])
        }
    }

    func cancelBefore(cancelEpoch: UInt64) {
        lock.lock()
        cancelBefore = max(cancelBefore, cancelEpoch)
        lock.unlock()
    }

    private func file(_ keyId: String) -> URL {
        directory.appendingPathComponent(Data(keyId.utf8).base64EncodedString().replacingOccurrences(of: "/", with: "_"))
    }

    private func confirmUserPresence(_ reason: String) -> Data? {
        guard asksIOS else { return nil }
        let done = DispatchSemaphore(value: 0)
        var outcome: (Bool, Error?) = (false, nil)
        LAContext().evaluatePolicy(.deviceOwnerAuthentication, localizedReason: reason) { success, error in
            outcome = (success, error)
            done.signal()
        }
        done.wait()
        guard outcome.0 else {
            let code = (outcome.1 as? LAError)?.code
            let cancelled = code == .userCancel || code == .appCancel || code == .systemCancel
            return failure(cancelled ? "authorization-cancelled" : "authorization-error", nil, (outcome.1 as NSError?)?.code ?? 0)
        }
        return nil
    }

    private func ok(_ payload: [String: Any]) -> Data? {
        try? JSONSerialization.data(withJSONObject: ["status": "ok", "payload": payload])
    }

    private func failure(_ stage: String, _ domain: String?, _ code: Int) -> Data? {
        var error: [String: Any] = ["stage": stage, "code": code, "description": "simulator stand-in refused"]
        if let domain { error["domain"] = domain }
        return try? JSONSerialization.data(withJSONObject: ["status": "error", "error": error])
    }
}
