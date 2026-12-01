import CryptoKit
import Darwin
import Dispatch
import Foundation
import LocalAuthentication
import Security

private let platformUnlockKeyApplicationLabel = "Facets unlock key"
private let platformUnlockCeremonyTimeoutSeconds = 120

private struct PlatformUnlockKeyCreateRequest: Decodable {
    let keyId: String
}

private struct PlatformUnlockKeyUnwrapRequest: Decodable {
    let keyId: String
    let peerPublicKeyBase64: String
    let reason: String
}

private struct PlatformUnlockKeyChallengeRequest: Decodable {
    let keyId: String
    let challengeBase64: String
    let reason: String
}

private struct PlatformUnlockKeyResponse<Payload: Encodable>: Encodable {
    let status: String
    let payload: Payload?
    let error: PlatformUnlockKeyErrorPayload?
}

private struct PlatformUnlockKeyErrorPayload: Encodable {
    let stage: String
    let domain: String?
    let code: Int?
    let description: String
}

private struct PlatformUnlockKeyCreatedPayload: Encodable {
    let keyId: String
    let publicKeyBase64: String
}

private struct PlatformUnlockKeyUnwrappedPayload: Encodable {
    let keyId: String
    let peerPublicKeyBase64: String
    let sharedSecretBase64: String
}

private struct PlatformUnlockKeySignedPayload: Encodable {
    let keyId: String
    let challengeBase64: String
    let signatureBase64: String
}

private struct PlatformUnlockKeysDiscardedPayload: Encodable {
    let discarded: Bool
}

private func platformUnlockDiagnosticDomain(_ error: Error?) -> String {
    guard let error else { return "native-error-missing" }
    if let decoding = error as? DecodingError {
        if case .dataCorrupted(_) = decoding { return "native-error-decode-data-corrupted" }
        if case .keyNotFound(_, _) = decoding { return "native-error-decode-key-missing" }
        if case .typeMismatch(_, _) = decoding { return "native-error-decode-type-mismatch" }
        if case .valueNotFound(_, _) = decoding { return "native-error-decode-value-missing" }
    }
    let value = error as NSError
    if value.domain == LAError.errorDomain {
        let causes: [Int: String] = [
            LAError.Code.authenticationFailed.rawValue: "native-error-la-auth-failed",
            LAError.Code.userCancel.rawValue: "native-error-la-user-cancel",
            LAError.Code.userFallback.rawValue: "native-error-la-user-fallback",
            LAError.Code.systemCancel.rawValue: "native-error-la-system-cancel",
            LAError.Code.passcodeNotSet.rawValue: "native-error-la-passcode-not-set",
            LAError.Code.biometryNotAvailable.rawValue: "native-error-la-biometry-unavailable",
            LAError.Code.biometryNotEnrolled.rawValue: "native-error-la-biometry-not-enrolled",
            LAError.Code.biometryLockout.rawValue: "native-error-la-biometry-lockout",
            LAError.Code.appCancel.rawValue: "native-error-la-app-cancel",
            LAError.Code.invalidContext.rawValue: "native-error-la-invalid-context",
            LAError.Code.notInteractive.rawValue: "native-error-la-not-interactive",
        ]
        return causes[value.code] ?? "native-error-la-unknown"
    }
    if value.domain == NSOSStatusErrorDomain {
        let causes: [Int: String] = [
            Int(errSecSuccess): "native-error-os-success",
            Int(errSecAuthFailed): "native-error-os-auth-failed",
            Int(errSecUserCanceled): "native-error-os-user-cancel",
            Int(errSecInteractionNotAllowed): "native-error-os-interaction-not-allowed",
            Int(errSecMissingEntitlement): "native-error-os-missing-entitlement",
            Int(errSecNotAvailable): "native-error-os-not-available",
            Int(errSecItemNotFound): "native-error-os-item-not-found",
            Int(errSecDuplicateItem): "native-error-os-duplicate-item",
            Int(errSecParam): "native-error-os-parameter-invalid",
            Int(errSecDecode): "native-error-os-decode-failed",
            Int(errSecAllocate): "native-error-os-allocation-failed",
            Int(errSecUnimplemented): "native-error-os-unimplemented",
            Int(errSecReadOnly): "native-error-os-read-only",
            Int(errSecNoSuchKeychain): "native-error-os-keychain-missing",
            Int(errSecInvalidKeychain): "native-error-os-keychain-invalid",
        ]
        return causes[value.code] ?? "native-error-os-unknown"
    }
    return "native-error-domain-unknown"
}

private struct PlatformUnlockKeyFailure: Error {
    let stage: String
    let domain: String?
    let code: Int?
    let description: String

    static func config(_ code: Int, _ description: String, stage: String = "config-error") -> PlatformUnlockKeyFailure {
        PlatformUnlockKeyFailure(stage: stage, domain: "platform-unlock-config", code: code, description: description)
    }

    static func status(_ stage: String, _ status: OSStatus, _ description: String) -> PlatformUnlockKeyFailure {
        PlatformUnlockKeyFailure(stage: stage, domain: platformUnlockDiagnosticDomain(NSError(domain: NSOSStatusErrorDomain, code: Int(status))), code: Int(status), description: description)
    }

    static func error(_ stage: String, _ error: Error?, _ description: String) -> PlatformUnlockKeyFailure {
        let nsError = error.map { $0 as NSError }
        return PlatformUnlockKeyFailure(stage: stage, domain: platformUnlockDiagnosticDomain(error), code: nsError?.code, description: description)
    }
}

private let lockCancelledFailure = PlatformUnlockKeyFailure(
    stage: "authorization-error",
    domain: "facets.platform-unlock-key",
    code: 3,
    description: "platform unlock ceremony cancelled because Facets locked"
)

@_cdecl("facets_platform_unlock_key_create")
public func facets_platform_unlock_key_create(
    _ requestJSON: UnsafePointer<CChar>?,
    _ cancelEpoch: UInt64
) -> UnsafeMutablePointer<CChar>? {
    platformUnlockKeyResponse(requestJSON: requestJSON, cancelEpoch: cancelEpoch) { (request: PlatformUnlockKeyCreateRequest, _) in
        try createPlatformUnlockKey(request)
    }
}

@_cdecl("facets_platform_unlock_key_unwrap")
public func facets_platform_unlock_key_unwrap(
    _ requestJSON: UnsafePointer<CChar>?,
    _ cancelEpoch: UInt64
) -> UnsafeMutablePointer<CChar>? {
    platformUnlockKeyResponse(requestJSON: requestJSON, cancelEpoch: cancelEpoch) { (request: PlatformUnlockKeyUnwrapRequest, ceremony) in
        var secret = try agreeUnderUserPresence(
            keyId: request.keyId,
            peerPublicKeyBase64: request.peerPublicKeyBase64,
            reason: request.reason,
            ceremony: ceremony
        )
        defer { secret.resetBytes(in: 0..<secret.count) }
        return PlatformUnlockKeyUnwrappedPayload(
            keyId: request.keyId,
            peerPublicKeyBase64: request.peerPublicKeyBase64,
            sharedSecretBase64: secret.base64EncodedString()
        )
    }
}

@_cdecl("facets_platform_unlock_key_sign_challenge")
public func facets_platform_unlock_key_sign_challenge(
    _ requestJSON: UnsafePointer<CChar>?,
    _ cancelEpoch: UInt64
) -> UnsafeMutablePointer<CChar>? {
    platformUnlockKeyResponse(requestJSON: requestJSON, cancelEpoch: cancelEpoch) { (request: PlatformUnlockKeyChallengeRequest, ceremony) in
        var answer = try agreeUnderUserPresence(
            keyId: request.keyId,
            peerPublicKeyBase64: request.challengeBase64,
            reason: request.reason,
            ceremony: ceremony
        )
        defer { answer.resetBytes(in: 0..<answer.count) }
        return PlatformUnlockKeySignedPayload(
            keyId: request.keyId,
            challengeBase64: request.challengeBase64,
            signatureBase64: answer.base64EncodedString()
        )
    }
}

@_cdecl("facets_platform_unlock_key_cancel_before")
public func facets_platform_unlock_key_cancel_before(_ cancelEpoch: UInt64) {
    PlatformUnlockCeremonies.shared.cancel(before: cancelEpoch)
}

@_cdecl("facets_platform_unlock_key_discard_all")
public func facets_platform_unlock_key_discard_all() -> UnsafeMutablePointer<CChar>? {
    let query: [String: Any] = [
        kSecClass as String: kSecClassKey,
        kSecAttrTokenID as String: kSecAttrTokenIDSecureEnclave,
        kSecAttrLabel as String: platformUnlockKeyApplicationLabel,
        kSecUseDataProtectionKeychain as String: true,
    ]
    let status = SecItemDelete(query as CFDictionary)
    guard status == errSecSuccess || status == errSecItemNotFound else {
        return encodeFailure(.status("key-discard-failed", status, "Facets unlock keys could not be deleted"))
    }
    return encodeResponse(PlatformUnlockKeyResponse(
        status: "ok",
        payload: PlatformUnlockKeysDiscardedPayload(discarded: true),
        error: nil
    ))
}

@_cdecl("facets_platform_unlock_key_free_string")
public func facets_platform_unlock_key_free_string(_ response: UnsafeMutablePointer<CChar>?) {
    free(response)
}

private final class PlatformUnlockCeremony: @unchecked Sendable {
    let cancelEpoch: UInt64
    private let lock = NSLock()
    private var cancelled = false
    private var contexts: [LAContext] = []

    init(cancelEpoch: UInt64) {
        self.cancelEpoch = cancelEpoch
    }

    var isCancelled: Bool {
        lock.lock()
        defer { lock.unlock() }
        return cancelled
    }

    func attach(_ context: LAContext) -> Bool {
        lock.lock()
        defer { lock.unlock() }
        guard !cancelled else {
            return false
        }
        contexts.append(context)
        return true
    }

    func cancel() {
        lock.lock()
        cancelled = true
        let attached = contexts
        contexts.removeAll()
        lock.unlock()
        for context in attached {
            context.invalidate()
        }
    }
}

private final class PlatformUnlockCeremonies: @unchecked Sendable {
    static let shared = PlatformUnlockCeremonies()

    private let lock = NSLock()
    private var cancelBefore: UInt64 = 0
    private var pending: [UUID: PlatformUnlockCeremony] = [:]

    func register(_ ceremonyID: UUID, cancelEpoch: UInt64) -> PlatformUnlockCeremony? {
        lock.lock()
        defer { lock.unlock() }
        guard cancelEpoch >= cancelBefore else {
            return nil
        }
        let ceremony = PlatformUnlockCeremony(cancelEpoch: cancelEpoch)
        pending[ceremonyID] = ceremony
        return ceremony
    }

    func remove(_ ceremonyID: UUID) {
        lock.lock()
        defer { lock.unlock() }
        pending.removeValue(forKey: ceremonyID)
    }

    func cancel(before cancelEpoch: UInt64) {
        lock.lock()
        cancelBefore = max(cancelBefore, cancelEpoch)
        let cancelled = pending.filter { $0.value.cancelEpoch < cancelBefore }
        for ceremonyID in cancelled.keys {
            pending.removeValue(forKey: ceremonyID)
        }
        lock.unlock()
        for ceremony in cancelled.values {
            ceremony.cancel()
        }
    }
}

private func platformUnlockKeyResponse<Request: Decodable, Payload: Encodable>(
    requestJSON: UnsafePointer<CChar>?,
    cancelEpoch: UInt64,
    operation: (Request, PlatformUnlockCeremony) throws -> Payload
) -> UnsafeMutablePointer<CChar>? {
    guard !Thread.isMainThread else {
        return encodeFailure(.config(5, "platform unlock key invoked on main thread"))
    }
    guard let requestJSON else {
        return encodeFailure(.config(1, "platform unlock key request missing"))
    }
    let request: Request
    do {
        request = try JSONDecoder().decode(Request.self, from: Data(String(cString: requestJSON).utf8))
    } catch {
        return encodeFailure(.error("request-decode-failed", error, "platform unlock key request invalid"))
    }
    guard SecureEnclave.isAvailable else {
        return encodeFailure(PlatformUnlockKeyFailure(
            stage: "secure-enclave-unavailable",
            domain: "facets.platform-unlock-key",
            code: 1,
            description: "this Mac has no Secure Enclave"
        ))
    }
    let ceremonyID = UUID()
    guard let ceremony = PlatformUnlockCeremonies.shared.register(ceremonyID, cancelEpoch: cancelEpoch) else {
        return encodeFailure(lockCancelledFailure)
    }
    defer {
        PlatformUnlockCeremonies.shared.remove(ceremonyID)
    }
    do {
        let payload = try operation(request, ceremony)
        guard !ceremony.isCancelled else {
            return encodeFailure(lockCancelledFailure)
        }
        return encodeResponse(PlatformUnlockKeyResponse(status: "ok", payload: payload, error: nil))
    } catch let failure as PlatformUnlockKeyFailure {
        return encodeFailure(ceremony.isCancelled ? lockCancelledFailure : failure)
    } catch {
        return encodeFailure(.error("bridge-error", error, "platform unlock key operation failed"))
    }
}

private func keyTag(_ keyId: String) throws -> Data {
    guard !keyId.isEmpty else {
        throw PlatformUnlockKeyFailure.config(3, "platform unlock key id invalid", stage: "key-id-empty")
    }
    guard keyId.utf8.count <= 128 else {
        throw PlatformUnlockKeyFailure.config(3, "platform unlock key id invalid", stage: "key-id-too-long")
    }
    return Data("app.facets.platform-unlock-key.\(keyId)".utf8)
}

private func platformUnlockAccessControl() throws -> SecAccessControl {
    var error: Unmanaged<CFError>?
    guard let access = SecAccessControlCreateWithFlags(
        kCFAllocatorDefault,
        kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
        [.privateKeyUsage, .userPresence],
        &error
    ) else {
        throw PlatformUnlockKeyFailure.error("access-control-failed", error?.takeRetainedValue(), "platform unlock key access control unavailable")
    }
    return access
}

private func createPlatformUnlockKey(_ request: PlatformUnlockKeyCreateRequest) throws -> PlatformUnlockKeyCreatedPayload {
    let tag = try keyTag(request.keyId)
    let attributes: [String: Any] = [
        kSecAttrKeyType as String: kSecAttrKeyTypeECSECPrimeRandom,
        kSecAttrKeySizeInBits as String: 256,
        kSecAttrTokenID as String: kSecAttrTokenIDSecureEnclave,
        kSecUseDataProtectionKeychain as String: true,
        kSecPrivateKeyAttrs as String: [
            kSecAttrIsPermanent as String: true,
            kSecAttrApplicationTag as String: tag,
            kSecAttrLabel as String: platformUnlockKeyApplicationLabel,
            kSecAttrAccessControl as String: try platformUnlockAccessControl(),
        ] as [String: Any],
    ]
    var error: Unmanaged<CFError>?
    guard let privateKey = SecKeyCreateRandomKey(attributes as CFDictionary, &error) else {
        throw PlatformUnlockKeyFailure.error("key-create-failed", error?.takeRetainedValue(), "Secure Enclave key creation failed")
    }
    return PlatformUnlockKeyCreatedPayload(
        keyId: request.keyId,
        publicKeyBase64: try publicKeyRepresentation(of: privateKey).base64EncodedString()
    )
}

private func publicKeyRepresentation(of privateKey: SecKey) throws -> Data {
    guard let publicKey = SecKeyCopyPublicKey(privateKey) else {
        throw PlatformUnlockKeyFailure.config(4, "Secure Enclave public key unavailable", stage: "public-key-copy-failed")
    }
    var error: Unmanaged<CFError>?
    guard let representation = SecKeyCopyExternalRepresentation(publicKey, &error) as Data? else {
        throw PlatformUnlockKeyFailure.error("public-key-export-failed", error?.takeRetainedValue(), "Secure Enclave public key export failed")
    }
    return representation
}

private func agreeUnderUserPresence(
    keyId: String,
    peerPublicKeyBase64: String,
    reason: String,
    ceremony: PlatformUnlockCeremony
) throws -> Data {
    let tag = try keyTag(keyId)
    guard let bytes = Data(base64Encoded: peerPublicKeyBase64) else {
        throw PlatformUnlockKeyFailure.config(6, "platform unlock peer key invalid", stage: "peer-key-encoding-invalid")
    }
    guard bytes.count == 65 else {
        throw PlatformUnlockKeyFailure.config(6, "platform unlock peer key invalid", stage: "peer-key-length-invalid")
    }
    let peerAttributes: [String: Any] = [
        kSecAttrKeyType as String: kSecAttrKeyTypeECSECPrimeRandom,
        kSecAttrKeyClass as String: kSecAttrKeyClassPublic,
        kSecAttrKeySizeInBits as String: 256,
    ]
    var peerError: Unmanaged<CFError>?
    guard let peer = SecKeyCreateWithData(bytes as CFData, peerAttributes as CFDictionary, &peerError) else {
        throw PlatformUnlockKeyFailure.error("peer-key-import-failed", peerError?.takeRetainedValue(), "platform unlock peer key invalid")
    }
    let context = LAContext()
    context.localizedReason = reason
    guard ceremony.attach(context) else {
        throw lockCancelledFailure
    }
    defer {
        context.invalidate()
    }
    let privateKey = try loadPlatformUnlockKey(tag: tag, context: context)
    try evaluateUserPresence(context: context, reason: reason)
    var error: Unmanaged<CFError>?
    guard let shared = SecKeyCopyKeyExchangeResult(
        privateKey,
        .ecdhKeyExchangeStandard,
        peer,
        [:] as CFDictionary,
        &error
    ) as Data? else {
        throw PlatformUnlockKeyFailure.error("key-agreement-failed", error?.takeRetainedValue(), "Secure Enclave key agreement failed")
    }
    return shared
}

private func evaluateUserPresence(context: LAContext, reason: String) throws {
    let semaphore = DispatchSemaphore(value: 0)
    let outcome = LockedEvaluationOutcome()
    let access = try platformUnlockAccessControl()
    context.evaluateAccessControl(
        access,
        operation: .useKeyKeyExchange,
        localizedReason: reason
    ) { success, error in
        outcome.finish(success: success, error: error)
        semaphore.signal()
    }
    if semaphore.wait(timeout: .now() + .seconds(platformUnlockCeremonyTimeoutSeconds)) == .timedOut {
        context.invalidate()
        throw PlatformUnlockKeyFailure(
            stage: "authorization-error",
            domain: "facets.platform-unlock-key",
            code: 1,
            description: "platform unlock prompt timed out"
        )
    }
    let (success, error) = outcome.take()
    guard success else {
        let code = (error as? LAError)?.code
        let cancelled = code == .userCancel || code == .appCancel || code == .systemCancel
        throw PlatformUnlockKeyFailure.error(
            cancelled ? "authorization-cancelled" : "authorization-error",
            error,
            "platform unlock prompt was not confirmed"
        )
    }
}

private final class LockedEvaluationOutcome: @unchecked Sendable {
    private let lock = NSLock()
    private var success = false
    private var error: Error?

    func finish(success: Bool, error: Error?) {
        lock.lock()
        defer { lock.unlock() }
        self.success = success
        self.error = error
    }

    func take() -> (Bool, Error?) {
        lock.lock()
        defer { lock.unlock() }
        return (success, error)
    }
}

private func loadPlatformUnlockKey(tag: Data, context: LAContext) throws -> SecKey {
    let query: [String: Any] = [
        kSecClass as String: kSecClassKey,
        kSecAttrKeyType as String: kSecAttrKeyTypeECSECPrimeRandom,
        kSecAttrKeyClass as String: kSecAttrKeyClassPrivate,
        kSecAttrApplicationTag as String: tag,
        kSecAttrTokenID as String: kSecAttrTokenIDSecureEnclave,
        kSecUseDataProtectionKeychain as String: true,
        kSecUseAuthenticationContext as String: context,
        kSecReturnRef as String: true,
    ]
    var item: CFTypeRef?
    let status = SecItemCopyMatching(query as CFDictionary, &item)
    if status == errSecItemNotFound {
        throw PlatformUnlockKeyFailure.status("key-not-found", status, "this Mac does not hold the Facets unlock key")
    }
    guard status == errSecSuccess else {
        throw PlatformUnlockKeyFailure.status("key-lookup-failed", status, "Secure Enclave key lookup failed")
    }
    guard let item else {
        throw PlatformUnlockKeyFailure.status("key-lookup-item-missing", status, "Secure Enclave key lookup failed")
    }
    guard CFGetTypeID(item) == SecKeyGetTypeID() else {
        throw PlatformUnlockKeyFailure.status("key-lookup-type-invalid", status, "Secure Enclave key lookup failed")
    }
    return item as! SecKey
}

private func encodeFailure(_ failure: PlatformUnlockKeyFailure) -> UnsafeMutablePointer<CChar>? {
    encodeResponse(PlatformUnlockKeyResponse<String>(
        status: "error",
        payload: nil,
        error: PlatformUnlockKeyErrorPayload(
            stage: failure.stage,
            domain: failure.domain,
            code: failure.code,
            description: failure.description
        )
    ))
}

private func encodeResponse<T: Encodable>(_ response: T) -> UnsafeMutablePointer<CChar>? {
    guard var data = try? JSONEncoder().encode(response), let copy = malloc(data.count + 1)?.assumingMemoryBound(to: CChar.self) else {
        return strdup(#"{"status":"error","payload":null,"error":{"stage":"bridge-error","domain":"platform-unlock-encoding","code":1,"description":"platform unlock response encoding failed"}}"#)
    }
    defer { data.resetBytes(in: 0..<data.count) }
    data.withUnsafeBytes { bytes in
        _ = memcpy(copy, bytes.baseAddress!, bytes.count)
    }
    copy[data.count] = 0
    return copy
}
