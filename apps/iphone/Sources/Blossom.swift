import SwiftUI
import UIKit

enum BlossomDesign {
    static let openMs = 1100.0
    static let crossfadeMs = 260.0
    static let paperAt = 0.86
    static let size = 0.42
    static let lift = 0.07
    static let tiltDegrees = 18.0
    static let turnDegrees = -12.0
    static let settleBy = 0.45
    static let liftSettleBy = 0.5
    static let firstPairFrom = 0.02
    static let firstPairTo = 0.6
    static let secondPairFrom = 0.14
    static let secondPairTo = 0.72
    static let foldDegrees = 166.0
    static let growFrom = 0.5
    static let growTo = 0.9
    static let overgrow = 1.12
    static let creaseFrom = 0.42
    static let creaseIn = 0.58
    static let creaseOut = 0.78
    static let creaseGone = 0.98
    static let groundGone = 0.87
    static let camera = 2.4
    static let hinge = 0.3

    static func restingBottom(width: Double, height: Double) -> Double {
        height * (0.5 - lift) + min(width, height) * size / 2
    }

    static func pairFlatMs(from: Double, to: Double) -> Double {
        var below = 0.0, above = 1.0
        for _ in 0..<40 {
            let x = (below + above) / 2
            if springy(x) < 1 { below = x } else { above = x }
        }
        return openMs * (from + below * (to - from))
    }

    static let cornersMs = [pairFlatMs(from: firstPairFrom, to: firstPairTo), pairFlatMs(from: secondPairFrom, to: secondPairTo)]
}


struct BlossomPolygon {
    let ruby: Bool
    let tone: Double
    let points: [CGPoint]
    let hinge: (from: CGPoint, to: CGPoint, amount: Double)?
}

struct BlossomScene {
    let polygons: [BlossomPolygon]
    let crease: [CGPoint]
    let creaseAlpha: Double
    let groundAlpha: Double
    let alpha: Double
}

private typealias Vec = SIMD3<Double>
private typealias D = BlossomDesign
private func seg(_ t: Double, _ a: Double, _ b: Double) -> Double { min(1, max(0, (t - a) / (b - a))) }
private func inOut(_ x: Double) -> Double { x < 0.5 ? 4 * x * x * x : 1 - pow(-2 * x + 2, 3) / 2 }
private func springy(_ x: Double) -> Double {
    let y = 0.5 * x + 0.5 * x * x * (3 - 2 * x) - 1
    return 1 + 2.2 * y * y * y + 1.2 * y * y
}
private func dot(_ a: Vec, _ b: Vec) -> Double { (a * b).sum() }
private func cross(_ a: Vec, _ b: Vec) -> Vec { Vec(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x) }
private func norm(_ a: Vec) -> Vec { a / max(dot(a, a).squareRoot(), .ulpOfOne) }
private func rotate(_ p: Vec, around o: Vec, _ u: Vec, by angle: Double) -> Vec {
    let v = p - o
    return o + v * cos(angle) + cross(u, v) * sin(angle) + u * dot(u, v) * (1 - cos(angle))
}
private let light = norm(Vec(-0.42, -0.62, 0.66))

extension BlossomScene {
    init(t: Double, width: Double, height: Double) {
        let half = min(width, height) * D.size / 2
        let grow = inOut(seg(t, D.growFrom, D.growTo))
        let scale = 1 + (max(width, height) / (2 * half) * D.overgrow - 1) * grow
        let settle = 1 - inOut(seg(t, 0, D.settleBy))
        let tilt = D.tiltDegrees * .pi / 180 * settle, turn = D.turnDegrees * .pi / 180 * settle
        let first = 1 - springy(seg(t, D.firstPairFrom, D.firstPairTo))
        let second = 1 - springy(seg(t, D.secondPairFrom, D.secondPairTo))
        let distance = D.camera * max(width, height)
        let centreY = height / 2 - D.lift * height * (1 - inOut(seg(t, 0, D.liftSettleBy)))
        func place(_ p: Vec) -> Vec {
            let s = p * scale
            let x = cos(turn) * s.x - sin(turn) * s.y, y = sin(turn) * s.x + cos(turn) * s.y
            return Vec(x, cos(tilt) * y - sin(tilt) * s.z, sin(tilt) * y + cos(tilt) * s.z)
        }
        func project(_ p: Vec) -> CGPoint {
            let f = distance / (distance - p.z)
            return CGPoint(x: width / 2 + p.x * f, y: centreY + p.y * f)
        }
        func polygon(_ corners: [Vec], hinge: (from: CGPoint, to: CGPoint, amount: Double)? = nil) -> (Double, BlossomPolygon) {
            let placed = corners.map(place)
            let normal = norm(cross(placed[1] - placed[0], placed[2] - placed[0]))
            let centre = placed.reduce(Vec(), +) / Double(placed.count)
            let facing = dot(normal, Vec(0, 0, distance) - centre) > 0
            let lit = dot(facing ? normal : -normal, light) - light.z
            return (centre.z, BlossomPolygon(ruby: !facing, tone: lit > 0 ? min(0.4, lit * 0.85) : -min(0.42, -lit),
                                             points: placed.map(project), hinge: hinge))
        }
        let n = Vec(0, -half, 0), e = Vec(half, 0, 0), s = Vec(0, half, 0), w = Vec(-half, 0, 0)
        let flaps = [(n, w, Vec(-half, -half, 0), first), (e, n, Vec(half, -half, 0), second),
                     (s, e, Vec(half, half, 0), first), (w, s, Vec(-half, half, 0), second)]
        let corners = flaps.map { a, b, corner, folded in
            let mid = (a + b) / 2, axis = norm(b - a)
            let angle = D.foldDegrees * .pi / 180 * folded
            let tip = rotate(corner, around: mid, cross(axis, corner - mid).z < 0 ? -axis : axis, by: angle)
            return polygon([a, b, tip], hinge: (from: project(place(mid)), to: project(place(tip)), amount: D.hinge * abs(sin(angle))))
        }
        polygons = [polygon([n, e, s, w]).1] + corners.sorted { $0.0 < $1.0 }.map(\.1)
        crease = [n, e, s, w, n].map { project(place($0)) }
        creaseAlpha = seg(t, D.creaseFrom, D.creaseIn) * (1 - seg(t, D.creaseOut, D.creaseGone))
        groundAlpha = 1 - seg(t, D.paperAt, D.groundGone)
        alpha = 1 - seg(t, D.paperAt, 1)
    }
}

@MainActor final class BlossomMotion: NSObject, ObservableObject {
    @Published private(set) var t = 1.0
    @Published private(set) var reduced = false
    @Published private(set) var stillOpening = false
    private var open: Bool?
    private var wasLocked = false
    private var goal = 1.0
    private var ms = D.openMs
    private var waiting = false
    private var waited = 0.0
    private var before: CFTimeInterval?
    private var link: CADisplayLink?

    func aim(open next: Bool?, ready: Bool, reduce: Bool) {
        if next == false && !wasLocked { announce("Facets is locked") }
        if next == true && ready && wasLocked { announce("Facets is open") }
        wasLocked = next == false || (next == true && !ready && wasLocked)
        let previous = open
        open = next
        stillOpening = false
        link?.invalidate()
        link = nil
        guard let next, previous != nil else {
            t = next == false ? 0 : 1
            return
        }
        reduced = reduce
        ms = reduce ? D.crossfadeMs : D.openMs
        waiting = next && !ready && t < 1
        goal = !next ? 0 : !waiting ? 1 : reduce ? 0 : D.paperAt
        guard t != goal || waiting else { return }
        waited = 0
        before = nil
        let link = CADisplayLink(target: self, selector: #selector(step))
        link.add(to: .main, forMode: .common)
        self.link = link
    }

    @objc private func step(_ link: CADisplayLink) {
        let elapsed = before.map { (link.timestamp - $0) * 1000 } ?? 0
        before = link.timestamp
        waited += elapsed
        let from = t
        let to = from < goal ? min(goal, from + elapsed / ms) : max(goal, from - elapsed / ms)
        t = to
        if waiting && waited >= ms && !stillOpening {
            stillOpening = true
            announce("Still opening…")
        }
        if to == goal && !(waiting && waited < ms) {
            link.invalidate()
            self.link = nil
        }
    }
}

struct BlossomCover: View {
    let open: Bool?
    let ready: Bool
    @StateObject private var motion = BlossomMotion()
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        GeometryReader { proxy in
            if open != nil && motion.t < 1 {
                let scene = BlossomScene(t: motion.reduced ? 0 : motion.t, width: proxy.size.width, height: proxy.size.height)
                Canvas { context, size in
                    context.fill(Path(CGRect(origin: .zero, size: size)), with: .style(Tokens.Tint.desk.opacity(scene.groundAlpha)))
                    context.opacity = scene.alpha
                    for polygon in scene.polygons {
                        let path = Path { $0.addLines(polygon.points); $0.closeSubpath() }
                        let face = polygon.ruby ? AnyShapeStyle(Tokens.Tint.primaryContainer) : AnyShapeStyle(Tokens.Tint.ground)
                        context.fill(path, with: .style(face))
                        context.stroke(path, with: .style(face), lineWidth: 0.8)
                        context.fill(path, with: .color(polygon.tone > 0 ? .white.opacity(polygon.tone) : .black.opacity(-polygon.tone)))
                        if let hinge = polygon.hinge, hinge.amount > 0.004 {
                            context.fill(path, with: .linearGradient(Gradient(colors: [.black.opacity(hinge.amount), .white.opacity(hinge.amount * 0.25)]),
                                                                     startPoint: hinge.from, endPoint: hinge.to))
                        }
                    }
                    let crease = Path { $0.addLines(scene.crease) }
                    context.stroke(crease, with: .style(Tokens.Tint.text.opacity(0.16 * scene.creaseAlpha)), lineWidth: 1)
                    context.stroke(crease.offsetBy(dx: 0, dy: 1), with: .color(.white.opacity(0.6 * scene.creaseAlpha)), lineWidth: 1)
                }
                .accessibilityHidden(true)
                .overlay {
                    if motion.stillOpening && open == true && !ready {
                        Text("Still opening…").font(Tokens.Typeface.status).foregroundStyle(Tokens.Tint.secondary)
                    }
                }
                .opacity(motion.reduced ? 1 - motion.t : 1)
            }
        }
        .ignoresSafeArea()
        .allowsHitTesting(false)
        .onChange(of: open, initial: true) { motion.aim(open: open, ready: ready, reduce: reduceMotion) }
        .onChange(of: ready) { motion.aim(open: open, ready: ready, reduce: reduceMotion) }
    }
}
