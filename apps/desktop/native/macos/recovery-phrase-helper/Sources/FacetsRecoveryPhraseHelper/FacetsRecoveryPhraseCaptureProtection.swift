import AppKit
import AVFoundation
import CoreMedia
import CoreVideo

@MainActor
final class RecoveryPhraseCaptureProtectedWordPanel: NSView {
    private let displayLayer = AVSampleBufferDisplayLayer()
    private let panelBackground: NSColor
    private let visibleTextColor: NSColor
    private var wordLabels: [NSTextField] = []
    private var pixelBuffer: CVPixelBuffer?

    init(frame: NSRect, background: NSColor, textColor: NSColor) {
        panelBackground = background
        visibleTextColor = textColor
        super.init(frame: frame)
        wantsLayer = true
        displayLayer.preventsCapture = true
        displayLayer.videoGravity = .resize
        displayLayer.frame = bounds
        layer?.addSublayer(displayLayer)
        isHidden = true
    }

    required init?(coder: NSCoder) {
        nil
    }

    override func layout() {
        super.layout()
        displayLayer.frame = bounds
    }

    override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        guard !wordLabels.isEmpty else {
            return
        }
        render()
    }

    func reveal(_ labels: [NSTextField]) -> Bool {
        wordLabels = labels
        guard render() else {
            clear()
            return false
        }
        isHidden = false
        return true
    }

    func clear() {
        isHidden = true
        wordLabels = []
        if let pixelBuffer {
            wipeRecoveryPhrasePixelBuffer(pixelBuffer)
        }
        displayLayer.sampleBufferRenderer.flush(removingDisplayedImage: true, completionHandler: nil)
        pixelBuffer = nil
    }

    @discardableResult
    private func render() -> Bool {
        let scale = window?.backingScaleFactor ?? NSScreen.main?.backingScaleFactor ?? 2
        let pixelWidth = Int((bounds.width * scale).rounded(.up))
        let pixelHeight = Int((bounds.height * scale).rounded(.up))
        guard pixelWidth > 0, pixelHeight > 0,
              let buffer = makeRecoveryPhrasePixelBuffer(width: pixelWidth, height: pixelHeight)
        else {
            return false
        }
        let drawn = drawRecoveryPhraseWords(into: buffer, scale: scale)
        guard drawn, let sampleBuffer = makeRecoveryPhraseSampleBuffer(buffer) else {
            wipeRecoveryPhrasePixelBuffer(buffer)
            return false
        }
        if let previous = pixelBuffer {
            wipeRecoveryPhrasePixelBuffer(previous)
        }
        pixelBuffer = buffer
        displayLayer.sampleBufferRenderer.flush(removingDisplayedImage: true, completionHandler: nil)
        displayLayer.sampleBufferRenderer.enqueue(sampleBuffer)
        return true
    }

    private func drawRecoveryPhraseWords(into buffer: CVPixelBuffer, scale: CGFloat) -> Bool {
        CVPixelBufferLockBaseAddress(buffer, [])
        defer { CVPixelBufferUnlockBaseAddress(buffer, []) }
        guard let colorSpace = CGColorSpace(name: CGColorSpace.sRGB),
              let context = CGContext(
                  data: CVPixelBufferGetBaseAddress(buffer),
                  width: CVPixelBufferGetWidth(buffer),
                  height: CVPixelBufferGetHeight(buffer),
                  bitsPerComponent: 8,
                  bytesPerRow: CVPixelBufferGetBytesPerRow(buffer),
                  space: colorSpace,
                  bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue
                      | CGBitmapInfo.byteOrder32Little.rawValue
              )
        else {
            return false
        }
        context.scaleBy(x: scale, y: scale)
        let previousContext = NSGraphicsContext.current
        NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
        defer { NSGraphicsContext.current = previousContext }

        panelBackground.setFill()
        bounds.fill()
        for label in wordLabels {
            guard let cell = label.cell?.copy() as? NSTextFieldCell else {
                return false
            }
            cell.textColor = visibleTextColor
            cell.draw(withFrame: convert(label.frame, from: label.superview), in: self)
            cell.stringValue = ""
        }
        return true
    }
}

private func makeRecoveryPhrasePixelBuffer(width: Int, height: Int) -> CVPixelBuffer? {
    var buffer: CVPixelBuffer?
    let attributes: [CFString: Any] = [
        kCVPixelBufferCGBitmapContextCompatibilityKey: true,
        kCVPixelBufferIOSurfacePropertiesKey: [String: Any](),
    ]
    let status = CVPixelBufferCreate(
        kCFAllocatorDefault,
        width,
        height,
        kCVPixelFormatType_32BGRA,
        attributes as CFDictionary,
        &buffer
    )
    guard status == kCVReturnSuccess, let buffer else {
        return nil
    }
    if let colorSpace = CGColorSpace(name: CGColorSpace.sRGB) {
        CVBufferSetAttachment(
            buffer,
            kCVImageBufferCGColorSpaceKey,
            colorSpace,
            .shouldPropagate
        )
    }
    return buffer
}

private func makeRecoveryPhraseSampleBuffer(_ buffer: CVPixelBuffer) -> CMSampleBuffer? {
    var format: CMVideoFormatDescription?
    guard CMVideoFormatDescriptionCreateForImageBuffer(
        allocator: kCFAllocatorDefault,
        imageBuffer: buffer,
        formatDescriptionOut: &format
    ) == noErr, let format else {
        return nil
    }
    var timing = CMSampleTimingInfo(
        duration: .invalid,
        presentationTimeStamp: .zero,
        decodeTimeStamp: .invalid
    )
    var sampleBuffer: CMSampleBuffer?
    guard CMSampleBufferCreateReadyWithImageBuffer(
        allocator: kCFAllocatorDefault,
        imageBuffer: buffer,
        formatDescription: format,
        sampleTiming: &timing,
        sampleBufferOut: &sampleBuffer
    ) == noErr, let sampleBuffer else {
        return nil
    }
    if let attachments = CMSampleBufferGetSampleAttachmentsArray(
        sampleBuffer,
        createIfNecessary: true
    ), CFArrayGetCount(attachments) > 0 {
        let attachment = unsafeBitCast(
            CFArrayGetValueAtIndex(attachments, 0),
            to: CFMutableDictionary.self
        )
        CFDictionarySetValue(
            attachment,
            Unmanaged.passUnretained(kCMSampleAttachmentKey_DisplayImmediately).toOpaque(),
            Unmanaged.passUnretained(kCFBooleanTrue).toOpaque()
        )
    }
    return sampleBuffer
}

private func wipeRecoveryPhrasePixelBuffer(_ buffer: CVPixelBuffer) {
    CVPixelBufferLockBaseAddress(buffer, [])
    defer { CVPixelBufferUnlockBaseAddress(buffer, []) }
    guard let base = CVPixelBufferGetBaseAddress(buffer) else {
        return
    }
    memset(base, 0, CVPixelBufferGetDataSize(buffer))
}
