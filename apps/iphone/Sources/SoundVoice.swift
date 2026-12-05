import Foundation

enum SoundDesign {
    static let wholeVolume = 65.0
    static let wholeRoot = 61.0
    static let wholeWarmth = 75.0
    static let wholeTop = 5500.0
    static let wholeBright = 6.0
    static let wholeLift = 43.0
    static let wholePaper = 46.0
    static let unlockInterval = 9.0
    static let unlockGap = 120.0
    static let unlockDecay = 420.0
    static let unlockCorners = 26.0
    static let unlockLevel = 75.0
    static let lockInterval = 4.0
    static let lockGap = 140.0
    static let lockDecay = 380.0
    static let lockDark = 65.0
    static let lockLevel = 55.0
    static let notificationInterval = 4.0
    static let notificationRegister = 12.0
    static let notificationEcho = 16.0
    static let notificationEchoDelay = 260.0
    static let notificationDecay = 320.0
    static let notificationLevel = 80.0
    static let doneSteps = 3.0
    static let doneGap = 80.0
    static let doneDecay = 260.0
    static let doneLevel = 65.0
    static let errorDepth = 12.0
    static let errorDull = 82.0
    static let errorDecay = 200.0
    static let errorCrumple = 4.0
    static let errorLevel = 50.0
}

enum FacetsSound: CaseIterable { case unlock, lock, notification, done, error }

enum SoundVoice {
    static let sampleRate = 48000.0
    private typealias D = SoundDesign
    private static let floor = 0.0001

    private static func hz(_ midi: Double) -> Double { 440 * pow(2, (midi - 69) / 12) }

    private static func fall(_ from: Double, _ start: Double, _ end: Double, _ t: Double) -> Double {
        t >= end ? floor : from * pow(floor / from, (t - start) / (end - start))
    }

    private static func biquad(lowpass: Bool, _ frequency: Double, _ q: Double) -> (Double) -> Double {
        let w = 2 * Double.pi * frequency / sampleRate
        let alpha = lowpass ? sin(w) / (2 * pow(10, q / 20)) : sin(w) / (2 * q)
        let b = lowpass ? [(1 - cos(w)) / 2, 1 - cos(w), (1 - cos(w)) / 2] : [alpha, 0, -alpha]
        let a0 = 1 + alpha, a1 = -2 * cos(w) / a0, a2 = (1 - alpha) / a0
        var x1 = 0.0, x2 = 0.0, y1 = 0.0, y2 = 0.0
        return { x in
            let y = (b[0] * x + b[1] * x1 + b[2] * x2) / a0 - a1 * y1 - a2 * y2
            x2 = x1; x1 = x; y2 = y1; y1 = y
            return y
        }
    }

    static func render(_ sound: FacetsSound, cornersMs: [Double] = []) -> [Float] {
        var seed: UInt32 = 0x9e37_79b9
        func noise() -> Double {
            seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5
            return Double(seed) / 4_294_967_296 * 2 - 1
        }
        var parts: [(start: Double, end: Double, at: (Double) -> Double)] = []
        @discardableResult func add(_ start: Double, _ end: Double, _ at: @escaping (Double) -> Double) -> Double {
            parts.append((start, end, at))
            return end
        }
        @discardableResult func tone(_ start: Double, _ end: Double, _ frequency: @escaping (Double) -> Double,
                                     _ gain: @escaping (Double) -> Double) -> Double {
            var phase = 0.0
            return add(start, end) { t in
                let v = sin(phase) * gain(t)
                phase += 2 * Double.pi * frequency(t) / sampleRate
                return v
            }
        }
        @discardableResult func grain(_ t0: Double, _ center: Double, _ level: Double, _ length: Double) -> Double {
            guard level > 0.001 else { return t0 }
            let filter = biquad(lowpass: false, center, 1.2)
            add(t0, t0 + length + 0.02) { t in filter(noise()) * fall(level, t0, t0 + length + 0.002, t) }
            return t0 + length
        }
        func body(_ t0: Double, _ frequency: Double, _ level: Double, _ decay: Double) -> Double {
            tone(t0, t0 + decay * 5 + 0.01, { _ in frequency }, { t in fall(level, t0, t0 + decay * 5, t) }) - 0.01
        }
        @discardableResult func note(_ t0: Double, _ frequency: Double, _ level: Double, _ decay: Double, _ flick: Double = 1) -> Double {
            let lifted = frequency * pow(2, -D.wholeLift / 1200)
            tone(t0, t0 + decay * 4 + 0.02, { t in t >= t0 + 0.012 ? frequency : lifted * pow(frequency / lifted, (t - t0) / 0.012) },
                 { t in t < t0 + 0.0025 ? level * (t - t0) / 0.0025 : fall(level, t0 + 0.0025, t0 + decay * 4, t) })
            let bright = D.wholeBright / 100
            if bright > 0.01 { tone(t0, t0 + 0.1, { _ in frequency * 2 }, { t in fall(level * bright * 0.5, t0, t0 + 0.09, t) }) }
            if flick > 0 { grain(t0, min(frequency * 4, 9000), level * flick * (D.wholePaper / 100) * 0.6, 0.006) }
            return t0 + decay * 4
        }

        var dark = 0.0
        var end = 0.0
        let root = hz(D.wholeRoot)
        switch sound {
        case .unlock:
            let top = root * pow(2, D.unlockInterval / 12), level = D.unlockLevel / 100, corner = level * D.unlockCorners / 100
            note(0, root, level * 0.55, D.unlockDecay / 1000 * 0.35)
            end = note(D.unlockGap / 1000, top, level, D.unlockDecay / 1000)
            for at in cornersMs.map({ $0 / 1000 }) {
                grain(at, 3500, corner * 0.5, 0.01)
                end = max(end, body(at + 0.002, top * 2, corner * 0.25, 0.012))
            }
        case .lock:
            let top = root * pow(2, D.lockInterval / 12), level = D.lockLevel / 100
            dark = D.lockDark / 100
            note(0, top, level * 0.8, D.lockDecay / 1000 * 0.35)
            end = note(D.lockGap / 1000, root, level * 0.75, D.lockDecay / 1000)
        case .notification:
            let low = hz(D.wholeRoot + D.notificationRegister), high = low * pow(2, D.notificationInterval / 12)
            let level = D.notificationLevel / 100
            note(0, low, level * 0.5, D.notificationDecay / 1000 * 0.3)
            end = note(0.065, high, level, D.notificationDecay / 1000 * 0.6)
            if D.notificationEcho > 0 {
                end = note(0.065 + D.notificationEchoDelay / 1000, high, level * D.notificationEcho / 100, D.notificationDecay / 1000 * 0.5, 0.3)
            }
        case .done:
            let figure: [Double] = D.doneSteps == 3 ? [0, 9, 12] : [0, 7], level = D.doneLevel / 100
            for (i, semitones) in figure.enumerated() {
                let step = Double(i)
                end = note(step * D.doneGap / 1000, hz(D.wholeRoot + semitones), level * (0.55 + 0.45 * step / Double(figure.count - 1)),
                           D.doneDecay / 1000 * (i == figure.count - 1 ? 1 : 0.3))
            }
        case .error:
            let level = D.errorLevel / 100
            dark = D.errorDull / 100
            end = note(0, hz(D.wholeRoot - D.errorDepth), level, D.errorDecay / 1000 / 3, 0.5)
            for i in 0..<Int(D.errorCrumple) { end = max(end, grain(0.012 + Double(i) * 0.017, 2200, level * 0.35, 0.01)) }
        }

        let k = 1 + D.wholeWarmth / 100 * 4, even = 0.1 * D.wholeWarmth / 100
        let top = biquad(lowpass: true, D.wholeTop * (1 - dark * 0.75), 0.5)
        let out = pow(D.wholeVolume / 100, 2) * 0.5
        return (0..<Int(((end + 0.03) * sampleRate).rounded(.up))).map { i in
            let t = Double(i) / sampleRate
            var x = 0.0
            for part in parts where t >= part.start && t < part.end { x += part.at(t) }
            x = max(-1, min(1, x))
            return Float(top(tanh(k * (x + even * x * x)) / tanh(k)) * out)
        }
    }
}
