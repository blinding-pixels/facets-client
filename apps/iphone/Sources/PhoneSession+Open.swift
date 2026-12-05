import Foundation

struct HostOpener: @unchecked Sendable {
    let directory: String
    let platform: NativePlatform
    let unlockKey: NativePlatformUnlockKey
    let screen: PhoneRecoveryPhraseScreen
    let linkScreen: PhoneDeviceLinkScreen
    let wordsScreen: PhoneVerificationWordsScreen

    nonisolated func open() -> FacetsHost {
        FacetsHost.open(applicationSupportDirectory: directory,
                        captureParserDirectory: Bundle.main.path(forResource: "capture-parser", ofType: nil) ?? "",
                        platform: platform,
                        platformUnlockKey: unlockKey, recoveryPhraseScreen: screen,
                        deviceLinkScreen: linkScreen, verificationWordsScreen: wordsScreen)
    }
}

extension PhoneSession {
    func reopen() async {
        guard let opener else { return }
        let closing = host
        replaceHost(await Task.detached { closing.close(); return opener.open() }.value)
        await refresh()
    }
}
