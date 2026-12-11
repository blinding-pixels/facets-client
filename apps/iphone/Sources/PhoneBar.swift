import SwiftUI
import UIKit

@MainActor final class Places: ObservableObject {
    @Published var path: [Destination] = [] { didSet { remember() } }
    @Published private(set) var recent: [Destination] = []
    @Published private(set) var homeResets = 0

    var here: Destination? { path.last { !$0.isHome }.map { Destination(spaceId: $0.spaceId, projectId: $0.projectId) } }

    func home() {
        if path.isEmpty { homeResets += 1 } else { path = [] }
    }

    func go(to place: Destination) {
        if let index = path.lastIndex(of: place) { return path.removeLast(path.count - index - 1) }
        path = (here.flatMap { path.lastIndex(of: $0) }.map { Array(path[...$0]) } ?? trail(to: here)) + [place]
    }

    func open(_ place: Destination) { path = trail(to: place) }

    private func trail(to place: Destination?) -> [Destination] {
        guard let place else { return [] }
        return place.projectId == nil ? [place] : [Destination(spaceId: place.spaceId), place]
    }

    private func remember() {
        guard let here else { return }
        recent = Array(([here] + recent.filter { $0 != here }).prefix(5))
    }
}

struct BarChoice: Identifiable {
    let title: String
    let go: () -> Void
    var id: String { title }
}

struct BarItem: Identifiable {
    let title: String
    let symbol: String
    var selected = false
    var prominent = false
    let tap: () -> Void
    var choicesTitle = ""
    var choices: [BarChoice] = []
    var hold: (() -> Void)?
    var id: String { title }
}

extension EnvironmentValues {
    @Entry var barHidden: Binding<Bool> = .constant(false)
    @Entry var recentPlaces: [Destination] = []
    @Entry var openPlace: (Destination) -> Void = { _ in }
}

struct HidesBar: ViewModifier {
    @Environment(\.barHidden) private var hidden

    func body(content: Content) -> some View {
        content.onAppear { hidden.wrappedValue = true }.onDisappear { hidden.wrappedValue = false }
    }
}

struct PhoneBar: View {
    @ObservedObject var session: PhoneSession
    @ObservedObject var places: Places
    let morph: Namespace.ID
    @State private var held: String?

    var body: some View {
        HStack(alignment: .top, spacing: 0) {
            ForEach(items) { BarButton(item: $0, morph: morph) }
        }
        .padding(.horizontal, Tokens.Spacing.tight)
        .background(Tokens.Tint.card, ignoresSafeAreaEdges: .bottom)
        .overlay(alignment: .top) { Rectangle().fill(Tokens.Tint.line).frame(height: 1) }
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
        .task(id: places.here) {
            guard let here = places.here, let projectId = here.projectId else { return }
            await session.hold(.documents(spaceId: here.spaceId, projectId: projectId))
        }
        .sheet(isPresented: Binding(get: { held != nil }, set: { if !$0 { held = nil } })) {
            let item = items.first { $0.title == held }
            BarChoices(title: item?.choicesTitle ?? "", choices: item?.choices ?? []) { held = nil }
                .modifier(MorphsFrom(id: held ?? "", in: morph))
                .platformPrompts(session)
        }
    }

    private var items: [BarItem] {
        let middle: [BarItem] = switch places.here {
        case nil: [place("Spaces", "square.stack", Destination(spaceId: "", surface: "spaces"), "Your Spaces", spaces), context]
        case let here? where here.projectId == nil:
            [place("Members", "person.2", Destination(spaceId: here.spaceId, surface: "members")),
             place("Projects", "folder", Destination(spaceId: here.spaceId, surface: "projects"), "Projects", projects(in: here))]
        case let here?:
            [place("Documents", "doc.text", Destination(spaceId: here.spaceId, projectId: here.projectId, surface: "documents"), "Documents", documents(in: here)),
             place("Timeline", "calendar.day.timeline.left", Destination(spaceId: here.spaceId, projectId: here.projectId, surface: "timeline"))]
        }
        let home = BarItem(title: "Home", symbol: "house", selected: places.here == nil && !middle.contains(where: \.selected), tap: places.home,
                           choicesTitle: "Roll-ups", choices: rollUps, hold: { held = "Home" })
        let capture = BarItem(title: "Capture", symbol: "plus", prominent: true, tap: { session.openAddSheet(nil) },
                              choices: [BarChoice(title: "Dictate", go: session.dictate)], hold: session.dictate)
        return [home] + middle + [capture]
    }

    private var context: BarItem {
        place("Recent", "clock.arrow.circlepath", Destination(spaceId: "", surface: "recent"), "Recent places", recent)
    }

    private func place(_ title: String, _ symbol: String, _ destination: Destination, _ choicesTitle: String = "",
                       _ choices: [BarChoice] = []) -> BarItem {
        BarItem(title: title, symbol: symbol, selected: places.path.contains(destination), tap: { places.go(to: destination) },
                choicesTitle: choicesTitle, choices: choices, hold: choices.isEmpty ? nil : { held = title })
    }

    private var rollUps: [BarChoice] {
        [BarChoice(title: "Today") { places.path = [] }]
            + [("Tasks across your Spaces", "tasks"), ("Timeline across your Spaces", "timeline"), ("Quick thoughts", "quick-thoughts")]
            .map { title, surface in BarChoice(title: title) { places.path = [Destination(spaceId: "", surface: surface)] } }
    }

    private var spaces: [BarChoice] {
        session.today.spaces.map { space in BarChoice(title: space.name) { places.open(Destination(spaceId: space.spaceId)) } }
    }

    private var recent: [BarChoice] {
        places.recent.compactMap { place in session.placeName(place).map { BarChoice(title: $0) { places.open(place) } } }
    }

    private func projects(in here: Destination) -> [BarChoice] {
        session.detail(here.spaceId).projects.filter(\.isAccessible).map { project in
            BarChoice(title: project.name) { places.go(to: Destination(spaceId: here.spaceId, projectId: project.sourceProjectId)) }
        }
    }

    private func documents(in here: Destination) -> [BarChoice] {
        guard let projectId = here.projectId,
              let project = session.detail(here.spaceId).projects.first(where: { $0.sourceProjectId == projectId }) else { return [] }
        let listing: QueryProjectDocumentsResponseDto? = session.held(.documents(spaceId: here.spaceId, projectId: projectId))
        return (listing?.documents ?? []).enumerated().filter { !$0.element.arriving }.map { index, document in
            BarChoice(title: "\(project.name) document \(index + 1)") {
                places.go(to: Destination(spaceId: here.spaceId, projectId: projectId, surface: "documents", documentId: document.documentId))
            }
        }
    }
}

struct BarButton: View {
    let item: BarItem
    let morph: Namespace.ID
    @State private var swelling = false
    @State private var held = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    private var holdFor: TimeInterval { UILongPressGestureRecognizer().minimumPressDuration }

    var body: some View {
        Button {
            if held { held = false } else { item.tap() }
        } label: {
            VStack(spacing: 2) {
                Image(systemName: item.symbol)
                    .font(Tokens.Typeface.heading)
                    .foregroundStyle(item.prominent ? AnyShapeStyle(Tokens.Tint.onPrimary) : AnyShapeStyle(tint))
                    .frame(minWidth: Tokens.Size.minimumHitTarget, minHeight: Tokens.Size.minimumHitTarget * 0.75)
                    .modifier(ProminentSurface(on: item.prominent))
                    .accessibilityHidden(true)
                Text(item.title)
                    .font(Tokens.Typeface.status)
                    .foregroundStyle(item.selected ? Tokens.Tint.selected : tint)
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
            }
            .scaleEffect(swelling ? 1.15 : 1)
            .matchedTransitionSource(id: item.prominent ? addMorphID : item.title, in: morph)
            .frame(maxWidth: .infinity, minHeight: Tokens.Size.minimumHitTarget)
            .overlay(alignment: .top) {
                if item.selected { Rectangle().fill(Tokens.Tint.primary).frame(height: 2).padding(.horizontal, Tokens.Spacing.regular) }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(BarPress(pressed: press))
        .simultaneousGesture(LongPressGesture(minimumDuration: holdFor).onEnded { _ in
            guard let hold = item.hold else { return }
            held = true
            swell(false)
            hold()
        })
        .accessibilityIdentifier("bar-\(item.title)")
        .accessibilityAddTraits(item.selected ? .isSelected : [])
        .accessibilityActions {
            ForEach(item.choices.reversed()) { choice in Button(choice.title, action: choice.go) }
        }
        .accessibilityShowsLargeContentViewer()
    }

    private var tint: Tokens.Paired { item.selected ? Tokens.Tint.primary : Tokens.Tint.secondary }

    private func press(_ down: Bool) {
        if down { held = false }
        swell(down)
    }

    private func swell(_ pressing: Bool) {
        guard item.hold != nil, !(pressing && reduceMotion) else { return }
        withAnimation(pressing ? .easeIn(duration: holdFor) : .spring) { swelling = pressing }
    }
}

private struct BarPress: ButtonStyle {
    let pressed: (Bool) -> Void

    func makeBody(configuration: Configuration) -> some View {
        configuration.label.onChange(of: configuration.isPressed) { pressed($1) }
    }
}

private struct ProminentSurface: ViewModifier {
    let on: Bool

    func body(content: Content) -> some View {
        if on { content.modifier(ControlSurface(prominent: true)) } else { content }
    }
}

struct BarChoices: View {
    let title: String
    let choices: [BarChoice]
    let close: () -> Void

    var body: some View {
        NavigationStack {
            FacetsList {
                if choices.isEmpty { Text("Nothing here yet.") }
                ForEach(choices) { choice in
                    Button(choice.title) {
                        close()
                        choice.go()
                    }
                }
            }
            .inlineTitle(title)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Close", action: close) } }
        }
        .presentationDetents([.medium, .large])
    }
}

struct RecentScreen: View {
    @ObservedObject var session: PhoneSession
    @Environment(\.recentPlaces) private var recent

    var body: some View {
        FacetsList {
            Section("Places you were") {
                if recent.isEmpty { Text("The Spaces and Projects you open show up here.") }
                ForEach(recent, id: \.self) { place in
                    if let name = session.placeName(place) { NavigationLink(name, value: place) }
                }
            }
        }
        .navigationTitle("Recent")
    }
}

extension PhoneSession {
    func placeName(_ place: Destination) -> String? {
        let detail = detail(place.spaceId)
        guard let space = detail.space else { return nil }
        guard let projectId = place.projectId else { return space.name }
        return detail.projects.first { $0.sourceProjectId == projectId && $0.isAccessible }.map { "\($0.name), in \(space.name)" }
    }
}
