import AudioToolbox
import AVFoundation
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
