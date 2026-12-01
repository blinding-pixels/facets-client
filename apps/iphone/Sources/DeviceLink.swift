import CoreImage.CIFilterBuiltins
import SwiftUI
import VisionKit

struct LinkCodePrompt: Identifiable {
    let id = UUID()
    let expiresAt: Date
    let finish: (NativeDeviceLinkAnswer) -> Void
}

struct ShownLinkCode: Identifiable {
    let id = UUID()
    let text: String
    let expiresAt: Date
    let finish: (String) -> Void
}

final class PhoneDeviceLinkScreen: NativeDeviceLinkScreen, @unchecked Sendable {
    weak var session: PhoneSession?

    func readCode(expiresAtUnixMs: UInt64) -> NativeDeviceLinkAnswer {
        waitOnMain { session, finish in
            session.present(LinkCodePrompt(expiresAt: Instant.date(ms: expiresAtUnixMs), finish: finish))
        } ?? .closed
    }

    func showCode(codeText: String, expiresAtUnixMs: UInt64) -> NativeDeviceLinkAnswer {
        let _: String? = waitOnMain { session, finish in
            session.present(ShownLinkCode(text: codeText, expiresAt: Instant.date(ms: expiresAtUnixMs), finish: finish))
        }
        return .closed
    }

    func closeCode() {
        DispatchQueue.main.async {
            self.session?.answerShownCode("done")
            self.session?.answerLinkPrompt(.closed)
        }
    }

    private func waitOnMain<T>(_ present: @escaping @MainActor (PhoneSession, @escaping (T) -> Void) -> Void) -> T? {
        let answered = DispatchSemaphore(value: 0)
        var answer: T?
        DispatchQueue.main.async {
            guard let session = self.session else { answered.signal(); return }
            present(session) { answer = $0; answered.signal() }
        }
        answered.wait()
        return answer
    }

}

enum LinkWords {
    static func refusal(_ refusal: AccountDeviceRefusalDto?) -> String {
        switch refusal {
        case .deviceLimitReached?: return "You use Facets on five devices. Remove one to add another."
        case .codeInvalid?: return "That code isn't a Facets link code. Start again for a new code."
        case .codeExpired?: return "The code expired before this iPhone used it. Start again for a new code."
        case .codeUsed?: return "That code was already used. Show a new code on your other device."
        case .cancelled?: return "Linking was cancelled. Nothing changed."
        case .otherAccount?: return "That code is from a different Facets account."
        case .messageRefused?: return "The other device's answer couldn't be read. Start again for a new code."
        case .connectionRequired?: return "Linking needs the internet. Try again when you're online."
        case .locked?: return "Unlock Facets to add a device."
        case .unavailable?: return "Facets couldn't start adding a device. Try again in a moment."
        default: return "That didn't finish. Try again."
        }
    }
}

struct LinkCodeView: View {
    let prompt: LinkCodePrompt
    let answer: (NativeDeviceLinkAnswer) -> Void
    @State private var typed = ""
    @State private var scanning = DataScannerViewController.isSupported && DataScannerViewController.isAvailable
    @State private var cameraNote: String?
    @Environment(\.times) private var times

    var body: some View {
        NavigationStack {
            FacetsForm {
                Section {
                    Text("On the phone or Mac you already use, open your account in Facets, choose Add a device, and point this iPhone at the code it shows.")
                }
                if scanning {
                    Section {
                        CodeScanner(found: { answer(.entered(code: $0)) }, unavailable: { cameraNote = $0; scanning = false })
                            .frame(minHeight: 280)
                            .accessibilityLabel("Camera, looking for the code on your other device")
                        Button("Type the code instead") { scanning = false }
                    }
                } else {
                    Section {
                        if let cameraNote { Text(cameraNote).foregroundStyle(Tokens.Tint.secondary) }
                        TextField("Code from your other device", text: $typed)
                            .textInputAutocapitalization(.never)
                            .autocorrectionDisabled()
                        Button("Link") { answer(.entered(code: typed.trimmingCharacters(in: .whitespacesAndNewlines))) }
                            .facetsButton(prominent: true)
                            .disabled(typed.trimmingCharacters(in: .whitespaces).isEmpty)
                    }
                }
                Section {
                    Text("This code works until \(times.words(prompt.expiresAt, .clock)).")
                        .foregroundStyle(Tokens.Tint.secondary)
                }
            }
            .navigationTitle("Link to your other device")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { answer(.closed) } }
            }
        }
        .interactiveDismissDisabled()
    }
}

struct ShowLinkCodeView: View {
    let shown: ShownLinkCode
    let answer: (String) -> Void
    @Environment(\.times) private var times

    var body: some View {
        NavigationStack {
            FacetsForm {
                Section {
                    Text("On your new phone or Mac, choose to link to a device you already use, then scan this code or type it in.")
                }
                Section {
                    if let image = Self.qr(shown.text) {
                        Image(uiImage: image)
                            .interpolation(.none)
                            .resizable()
                            .scaledToFit()
                            .frame(maxWidth: .infinity)
                            .accessibilityLabel("Link code as a QR code")
                    }
                    Text(shown.text)
                        .font(Tokens.Typeface.code(.body))
                        .textSelection(.enabled)
                        .accessibilityLabel("Link code: \(shown.text)")
                }
                Section {
                    Text("This code works until \(times.words(shown.expiresAt, .clock)). Facets adds the device to every Space when it answers.")
                        .foregroundStyle(Tokens.Tint.secondary)
                }
            }
            .navigationTitle("Add a device")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { answer("closed") } }
            }
        }
        .interactiveDismissDisabled()
    }

    static func qr(_ text: String) -> UIImage? {
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(text.utf8)
        filter.correctionLevel = "M"
        guard let output = filter.outputImage?.transformed(by: CGAffineTransform(scaleX: 8, y: 8)),
              let image = CIContext().createCGImage(output, from: output.extent) else { return nil }
        return UIImage(cgImage: image)
    }
}

struct CodeScanner: UIViewControllerRepresentable {
    let found: (String) -> Void
    let unavailable: (String) -> Void

    static func words(_ reason: DataScannerViewController.ScanningUnavailable) -> String {
        switch reason {
        case .cameraRestricted: "Camera access is off for Facets, so type the code instead."
        default: "The camera isn't available, so type the code instead."
        }
    }

    func makeUIViewController(context: Context) -> ScannerHostController {
        ScannerHostController(coordinator: context.coordinator, unavailable: unavailable)
    }

    func updateUIViewController(_ controller: ScannerHostController, context: Context) {}

    func makeCoordinator() -> Coordinator { Coordinator(found: found, unavailable: unavailable) }

    final class ScannerHostController: UIViewController {
        private let scanner: DataScannerViewController
        private let unavailable: (String) -> Void
        private var started = false

        init(coordinator: Coordinator, unavailable: @escaping (String) -> Void) {
            self.scanner = DataScannerViewController(recognizedDataTypes: [.barcode(symbologies: [.qr])],
                                                     qualityLevel: .balanced, isHighlightingEnabled: true)
            self.unavailable = unavailable
            super.init(nibName: nil, bundle: nil)
            self.scanner.delegate = coordinator
        }

        @available(*, unavailable)
        required init?(coder: NSCoder) { nil }

        override func viewDidLoad() {
            super.viewDidLoad()
            addChild(scanner)
            scanner.view.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(scanner.view)
            NSLayoutConstraint.activate([
                scanner.view.leadingAnchor.constraint(equalTo: view.leadingAnchor),
                scanner.view.trailingAnchor.constraint(equalTo: view.trailingAnchor),
                scanner.view.topAnchor.constraint(equalTo: view.topAnchor),
                scanner.view.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            ])
            scanner.didMove(toParent: self)
        }

        override func viewDidAppear(_ animated: Bool) {
            super.viewDidAppear(animated)
            guard !started else { return }
            started = true
            if (try? scanner.startScanning()) == nil {
                unavailable(CodeScanner.words(DataScannerViewController.isAvailable ? .unsupported : .cameraRestricted))
            }
        }

        override func viewWillDisappear(_ animated: Bool) {
            super.viewWillDisappear(animated)
            scanner.stopScanning()
            started = false
        }
    }

    final class Coordinator: NSObject, DataScannerViewControllerDelegate {
        private var found: ((String) -> Void)?
        private let unavailable: (String) -> Void

        init(found: @escaping (String) -> Void, unavailable: @escaping (String) -> Void) {
            self.found = found
            self.unavailable = unavailable
        }

        func dataScanner(_ scanner: DataScannerViewController, becameUnavailableWithError error: DataScannerViewController.ScanningUnavailable) {
            unavailable(CodeScanner.words(error))
        }

        func dataScanner(_ scanner: DataScannerViewController, didAdd items: [RecognizedItem], allItems: [RecognizedItem]) {
            for case let .barcode(code) in items {
                guard let payload = code.payloadStringValue, let found else { continue }
                self.found = nil
                scanner.stopScanning()
                found(payload)
                return
            }
        }
    }
}
