import AudioToolbox
import AVFoundation
import Speech
import UIKit

@MainActor final class FacetsSounds {
    private var ids: [FacetsSound: SystemSoundID] = [:]
    private var notificationSamples: [Float]?
    private var muted = false
    private var on: Bool?
    private var unlockWaiting = false
    var observe: (String) -> Void = { _ in }

    init(cornersMs: [Double]) {
        Task.detached(priority: .utility) {
            let rendered = FacetsSound.allCases.map { sound in
                let samples = SoundVoice.render(sound, cornersMs: cornersMs)
                return (sound, samples, FacetsSounds.register(samples, as: "Facets \(sound).wav"))
            }
            await self.keep(rendered)
        }
    }

    func mute() { muted = true }

    nonisolated private static func register(_ samples: [Float], as name: String) -> SystemSoundID? {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(name)
        let settings: [String: Any] = [AVFormatIDKey: kAudioFormatLinearPCM, AVSampleRateKey: SoundVoice.sampleRate, AVNumberOfChannelsKey: 1, AVLinearPCMBitDepthKey: 16]
        guard let format = AVAudioFormat(standardFormatWithSampleRate: SoundVoice.sampleRate, channels: 1),
              let buffer = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: AVAudioFrameCount(samples.count)),
              let file = try? AVAudioFile(forWriting: url, settings: settings) else { return nil }
        buffer.frameLength = buffer.frameCapacity
        buffer.floatChannelData?[0].update(from: samples, count: samples.count)
        guard (try? file.write(from: buffer)) != nil else { return nil }
        file.close()
        var id: SystemSoundID = 0
        return AudioServicesCreateSystemSoundID(url as CFURL, &id) == noErr ? id : nil
    }

    private func keep(_ rendered: [(FacetsSound, [Float], SystemSoundID?)]) {
        for (sound, samples, id) in rendered {
            if sound == .notification { notificationSamples = samples }
            ids[sound] = id
        }
        observe("cached \(ids.count)")
    }

    var notification: [Float] { notificationSamples ?? SoundVoice.render(.notification) }

    func play(_ sound: FacetsSound) {
        feel(sound)
        guard let on else {
            unlockWaiting = sound == .unlock
            return
        }
        if on { start(sound) }
    }

    private func feel(_ sound: FacetsSound) {
        switch sound {
        case .lock:
            let tap = UIImpactFeedbackGenerator(style: .light)
            tap.prepare()
            tap.impactOccurred()
            observe("haptic lock light")
        case .unlock, .done, .error:
            let feedback = UINotificationFeedbackGenerator()
            feedback.prepare()
            feedback.notificationOccurred(sound == .error ? .error : .success)
            observe("haptic \(sound) \(sound == .error ? "error" : "success")")
        case .notification: break
        }
    }

    func turn(_ next: Bool) -> Bool {
        defer { on = next }
        if unlockWaiting && next { start(.unlock) }
        unlockWaiting = false
        return on != next
    }

    private func start(_ sound: FacetsSound) {
        guard let id = ids[sound] else { return }
        if !muted { AudioServicesPlaySystemSound(id) }
        observe("played \(sound)")
    }
}

@MainActor final class Dictation {
    private var running: Task<Void, Never>?

    func start(_ work: @escaping () async -> Void) {
        stop()
        running = Task { await work() }
    }

    func stop() {
        running?.cancel()
        running = nil
    }

    func listen(_ heard: @escaping (String) -> Void) async throws -> String? {
        guard await AVAudioApplication.requestRecordPermission() else {
            return "Facets can't hear you. Turn on the microphone for Facets in Settings to dictate."
        }
        guard let locale = await SpeechTranscriber.supportedLocale(equivalentTo: .current) else { return "Dictation isn't available in your language." }
        let transcriber = SpeechTranscriber(locale: locale, preset: .progressiveTranscription)
        if let install = try await AssetInventory.assetInstallationRequest(supporting: [transcriber]) { try await install.downloadAndInstall() }
        let audio = AVAudioSession.sharedInstance()
        try audio.setCategory(.record, mode: .measurement)
        try audio.setActive(true)
        let engine = AVAudioEngine()
        let spoken = engine.inputNode.outputFormat(forBus: 0)
        guard let wanted = await SpeechAnalyzer.bestAvailableAudioFormat(compatibleWith: [transcriber]),
              let converter = AVAudioConverter(from: spoken, to: wanted) else { return "Dictation isn't available on this iPhone." }
        let (inputs, feed) = AsyncStream<AnalyzerInput>.makeStream()
        engine.inputNode.installTap(onBus: 0, bufferSize: 4096, format: spoken) { buffer, _ in
            let room = AVAudioFrameCount(Double(buffer.frameLength) * wanted.sampleRate / spoken.sampleRate) + 1
            guard let converted = AVAudioPCMBuffer(pcmFormat: wanted, frameCapacity: room) else { return }
            var given = false
            converter.convert(to: converted, error: nil) { _, status in
                status.pointee = given ? .noDataNow : .haveData
                defer { given = true }
                return given ? nil : buffer
            }
            feed.yield(AnalyzerInput(buffer: converted))
        }
        defer {
            engine.inputNode.removeTap(onBus: 0)
            engine.stop()
            feed.finish()
            try? audio.setActive(false, options: .notifyOthersOnDeactivation)
        }
        engine.prepare()
        try engine.start()
        let analyzer = SpeechAnalyzer(modules: [transcriber])
        try await analyzer.start(inputSequence: inputs)
        var said = AttributedString()
        try await withTaskCancellationHandler {
            for try await result in transcriber.results {
                if result.isFinal { said += result.text }
                heard(String((result.isFinal ? said : said + result.text).characters))
            }
        } onCancel: {
            Task { await analyzer.cancelAndFinishNow() }
        }
        return nil
    }
}
