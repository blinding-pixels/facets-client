import Foundation

public final class SecureEnclavePlatformUnlockKey: NativePlatformUnlockKey, @unchecked Sendable {
    public init() {}

    public func perform(operation: PlatformUnlockOperation, requestJson: String, cancelEpoch: UInt64) -> UInt64 {
        let response = requestJson.withCString { request -> UnsafeMutablePointer<CChar>? in
            switch operation {
            case .create:
                return facets_platform_unlock_key_create(request, cancelEpoch)
            case .unwrap:
                return facets_platform_unlock_key_unwrap(request, cancelEpoch)
            case .signChallenge:
                return facets_platform_unlock_key_sign_challenge(request, cancelEpoch)
            case .discardAll:
                return facets_platform_unlock_key_discard_all()
            }
        }
        return UInt64(UInt(bitPattern: response))
    }

    public func release(response: UInt64) {
        facets_platform_unlock_key_free_string(UnsafeMutablePointer<CChar>(bitPattern: UInt(response)))
    }

    public func cancelBefore(cancelEpoch: UInt64) {
        facets_platform_unlock_key_cancel_before(cancelEpoch)
    }
}
