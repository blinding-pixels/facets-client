import SwiftUI

@main
struct FacetsPhoneApp: App {
    @UIApplicationDelegateAdaptor(PushWakes.self) private var pushWakes
    @StateObject private var session: PhoneSession

    init() {
        Tokens.Typeface.register()
        let session = openPhoneSession()
        _session = StateObject(wrappedValue: session)
        BackgroundRefresh.register()
    }

    var body: some Scene {
        WindowGroup { PhoneRoot(session: session) }
    }
}
