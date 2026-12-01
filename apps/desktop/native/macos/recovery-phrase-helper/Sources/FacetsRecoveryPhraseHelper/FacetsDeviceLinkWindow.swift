import AppKit
@preconcurrency import AVFoundation
import CoreImage
import Dispatch
import Foundation
import VideoToolbox
import Vision

struct DeviceLinkNativeRequest: Decodable {
    let codeText: String?
    let expiresAtUnixMs: UInt64
}

private struct DeviceLinkNativeResponse: Encodable {
    let status: String
    let codeText: String?
}

func facetsDeviceLinkRender(_ text: String) -> CGImage? {
    guard let filter = CIFilter(name: "CIQRCodeGenerator") else { return nil }
    filter.setValue(Data(text.utf8), forKey: "inputMessage")
    filter.setValue("M", forKey: "inputCorrectionLevel")
    guard let image = filter.outputImage?.transformed(by: CGAffineTransform(scaleX: 8, y: 8)) else {
        return nil
    }
    return CIContext().createCGImage(image, from: image.extent)
}

func facetsDeviceLinkDecode(_ image: CGImage) -> String? {
    let request = VNDetectBarcodesRequest()
    request.symbologies = [.qr]
    try? VNImageRequestHandler(cgImage: image).perform([request])
    return request.results?.compactMap(\.payloadStringValue).first
}

@_cdecl("facets_native_device_link_show")
public func facets_native_device_link_show(
    _ requestJSON: UnsafePointer<CChar>?,
    _ cancelEpoch: UInt64
) -> UnsafeMutablePointer<CChar>? {
    strdup(deviceLinkWindowResponse(requestJSON, cancelEpoch: cancelEpoch, entering: false))
}

@_cdecl("facets_native_device_link_enter")
public func facets_native_device_link_enter(
    _ requestJSON: UnsafePointer<CChar>?,
    _ cancelEpoch: UInt64
) -> UnsafeMutablePointer<CChar>? {
    strdup(deviceLinkWindowResponse(requestJSON, cancelEpoch: cancelEpoch, entering: true))
}

@_cdecl("facets_native_device_link_cancel_before")
public func facets_native_device_link_cancel_before(_ cancelEpoch: UInt64) {
    let cancelled = DeviceLinkRequests.shared.cancel(before: cancelEpoch)
    Task { @MainActor in
        for controller in cancelled { controller.finish(status: "cancelled", codeText: nil) }
    }
}

private func encodeDeviceLinkResponse(_ status: String, _ codeText: String? = nil) -> String {
    let data = (try? JSONEncoder().encode(DeviceLinkNativeResponse(status: status, codeText: codeText))) ?? Data()
    return String(decoding: data, as: UTF8.self)
}

private func deviceLinkWindowResponse(
    _ requestJSON: UnsafePointer<CChar>?,
    cancelEpoch: UInt64,
    entering: Bool
) -> String {
    guard !Thread.isMainThread,
          let requestJSON,
          let request = try? JSONDecoder().decode(
              DeviceLinkNativeRequest.self,
              from: Data(String(cString: requestJSON).utf8)
          ),
          entering || request.codeText?.isEmpty == false
    else {
        return encodeDeviceLinkResponse("invalid-native-device-link-input")
    }
    let semaphore = DispatchSemaphore(value: 0)
    let box = DeviceLinkResponseBox()
    let id = UUID()
    guard DeviceLinkRequests.shared.register(id, cancelEpoch: cancelEpoch) else {
        return encodeDeviceLinkResponse("cancelled")
    }
    defer { DeviceLinkRequests.shared.remove(id) }
    Task { @MainActor in
        let controller = DeviceLinkWindowController(request: request, entering: entering) { response in
            if box.finish(response) { semaphore.signal() }
        }
        guard DeviceLinkRequests.shared.attach(id, controller) else {
            controller.finish(status: "cancelled", codeText: nil)
            return
        }
        controller.arm()
        controller.present()
    }
    semaphore.wait()
    return box.take()
}

final class DeviceLinkRequests: @unchecked Sendable {
    static let shared = DeviceLinkRequests()
    private let lock = NSLock()
    private var cancelBefore: UInt64 = 0
    private var epochs: [UUID: UInt64] = [:]
    private var controllers: [UUID: DeviceLinkWindowController] = [:]

    func register(_ id: UUID, cancelEpoch: UInt64) -> Bool {
        lock.lock()
        defer { lock.unlock() }
        guard cancelEpoch >= cancelBefore else { return false }
        epochs[id] = cancelEpoch
        return true
    }

    func attach(_ id: UUID, _ controller: DeviceLinkWindowController) -> Bool {
        lock.lock()
        defer { lock.unlock() }
        guard epochs[id] != nil else { return false }
        controllers[id] = controller
        return true
    }

    func remove(_ id: UUID) {
        lock.lock()
        defer { lock.unlock() }
        epochs.removeValue(forKey: id)
        controllers.removeValue(forKey: id)
    }

    func cancel(before cancelEpoch: UInt64) -> [DeviceLinkWindowController] {
        lock.lock()
        defer { lock.unlock() }
        cancelBefore = max(cancelBefore, cancelEpoch)
        let cancelled = epochs.filter { $0.value < cancelBefore }.map(\.key)
        for id in cancelled { epochs.removeValue(forKey: id) }
        return cancelled.compactMap { controllers.removeValue(forKey: $0) }
    }
}

private final class DeviceLinkResponseBox: @unchecked Sendable {
    private let lock = NSLock()
    private var response = encodeDeviceLinkResponse("native-device-link-window-unavailable")
    private var finished = false

    func finish(_ response: String) -> Bool {
        lock.lock()
        defer { lock.unlock() }
        guard !finished else { return false }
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
final class DeviceLinkWindowController: NSObject, NSWindowDelegate,
    AVCaptureVideoDataOutputSampleBufferDelegate
{
    private let request: DeviceLinkNativeRequest
    private let entering: Bool
    private let onFinish: (String) -> Void
    private var window: NSWindow?
    private var expiry: Timer?
    private var capture: AVCaptureSession?
    private let entry = NSTextField()
    private let status = NSTextField(wrappingLabelWithString: "")
    private var didFinish = false

    init(
        request: DeviceLinkNativeRequest,
        entering: Bool,
        onFinish: @escaping (String) -> Void
    ) {
        self.request = request
        self.entering = entering
        self.onFinish = onFinish
    }

    func arm() {
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 420, height: entering ? 300 : 520),
            styleMask: [.titled, .closable],
            backing: .buffered,
            defer: false
        )
        window.title = entering ? "Link this Mac" : "Add a device"
        window.isReleasedWhenClosed = false
        window.sharingType = .none
        window.delegate = self
        let stack = NSStackView()
        stack.orientation = .vertical
        stack.edgeInsets = NSEdgeInsets(top: 20, left: 20, bottom: 20, right: 20)
        let lineWidth: CGFloat = 380
        let wrapped = { (text: String) -> NSTextField in
            let label = NSTextField(wrappingLabelWithString: text)
            label.preferredMaxLayoutWidth = lineWidth
            return label
        }
        if entering {
            stack.addArrangedSubview(wrapped(
                "Scan the code shown on your other device, or paste or type its text."))
            entry.placeholderString = "Code"
            entry.setAccessibilityLabel("Code from your other device")
            entry.usesSingleLineMode = false
            entry.cell?.wraps = true
            entry.cell?.isScrollable = false
            entry.widthAnchor.constraint(equalToConstant: lineWidth).isActive = true
            entry.heightAnchor.constraint(greaterThanOrEqualToConstant: 96).isActive = true
            stack.addArrangedSubview(entry)
            status.preferredMaxLayoutWidth = lineWidth
            stack.addArrangedSubview(NSButton(title: "Scan with camera", target: self, action: #selector(scan)))
            stack.addArrangedSubview(NSButton(title: "Use this code", target: self, action: #selector(useCode)))
            stack.addArrangedSubview(status)
        } else if let codeText = request.codeText {
            stack.addArrangedSubview(wrapped(
                "On your other device, scan this code or type the text below."))
            if let image = facetsDeviceLinkRender(codeText) {
                let view = NSImageView(image: NSImage(cgImage: image, size: NSSize(width: 280, height: 280)))
                view.setAccessibilityLabel("Code to scan")
                stack.addArrangedSubview(view)
            }
            let text = wrapped(codeText)
            text.font = .monospacedSystemFont(ofSize: 13, weight: .regular)
            text.isSelectable = true
            text.setAccessibilityLabel("Code text")
            stack.addArrangedSubview(text)
        }
        stack.addArrangedSubview(NSButton(title: "Cancel", target: self, action: #selector(cancelled)))
        window.contentView = stack
        self.window = window
        let now = UInt64(Date().timeIntervalSince1970 * 1000)
        let remaining = request.expiresAtUnixMs > now ? Double(request.expiresAtUnixMs - now) / 1000 : 0
        expiry = Timer.scheduledTimer(withTimeInterval: remaining, repeats: false) { [weak self] _ in
            Task { @MainActor in self?.finish(status: "expired", codeText: nil) }
        }
    }

    func present() {
        NSApp.activate(ignoringOtherApps: true)
        window?.center()
        window?.makeKeyAndOrderFront(nil)
    }

    var contentView: NSView? { window?.contentView }


    func finish(status: String, codeText: String?) {
        guard !didFinish else { return }
        didFinish = true
        expiry?.invalidate()
        capture?.stopRunning()
        window?.orderOut(nil)
        window = nil
        onFinish(encodeDeviceLinkResponse(status, codeText))
    }

    @objc private func useCode() {
        let text = entry.stringValue.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return }
        finish(status: "entered", codeText: text)
    }

    @objc private func cancelled() {
        finish(status: "cancelled", codeText: nil)
    }

    @objc private func scan() {
        guard capture == nil else { return }
        guard let camera = AVCaptureDevice.default(for: .video),
              let input = try? AVCaptureDeviceInput(device: camera)
        else {
            status.stringValue = "This Mac has no camera Facets can use. Paste or type the code instead."
            return
        }
        status.stringValue = "Hold the code on your other device up to this Mac's camera."
        let session = AVCaptureSession()
        let output = AVCaptureVideoDataOutput()
        output.setSampleBufferDelegate(self, queue: DispatchQueue(label: "facets.device-link.scan"))
        guard session.canAddInput(input), session.canAddOutput(output) else { return }
        session.addInput(input)
        session.addOutput(output)
        capture = session
        DispatchQueue.global(qos: .userInitiated).async { session.startRunning() }
    }

    nonisolated func captureOutput(
        _ output: AVCaptureOutput,
        didOutput sampleBuffer: CMSampleBuffer,
        from connection: AVCaptureConnection
    ) {
        guard let pixels = CMSampleBufferGetImageBuffer(sampleBuffer) else { return }
        var image: CGImage?
        VTCreateCGImageFromCVPixelBuffer(pixels, options: nil, imageOut: &image)
        guard let image, let text = facetsDeviceLinkDecode(image) else { return }
        Task { @MainActor in self.finish(status: "entered", codeText: text) }
    }

    func windowWillClose(_ notification: Notification) {
        finish(status: "cancelled", codeText: nil)
    }
}
