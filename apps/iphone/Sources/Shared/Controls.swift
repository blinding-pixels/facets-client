import SwiftUI

struct FacetsButton: ButtonStyle {
    let prominent: Bool
    var fillsRow = false
    @Environment(\.isEnabled) private var enabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(prominent ? Tokens.Typeface.emphasis : Tokens.Typeface.action)
            .foregroundStyle(prominent ? Tokens.Tint.onPrimary : Tokens.Tint.text)
            .multilineTextAlignment(.center)
            .padding(.horizontal, Tokens.Spacing.regular)
            .padding(.vertical, Tokens.Spacing.tight)
            .frame(maxWidth: fillsRow ? .infinity : nil, minHeight: Tokens.Size.minimumHitTarget)
            .modifier(ControlSurface(prominent: prominent))
            .opacity(enabled ? 1 : 0.6)
            .scaleEffect(configuration.isPressed ? 0.98 : 1)
    }
}

struct ControlSurface: ViewModifier {
    let prominent: Bool
    @Environment(\.colorScheme) private var scheme

    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: Tokens.Radius.control)
        content
            .background(prominent ? AnyShapeStyle(fold) : AnyShapeStyle(Tokens.Tint.ground), in: shape)
            .overlay { if !prominent { shape.strokeBorder(Tokens.Tint.border) } }
            .shadow(color: prominent ? Tokens.Tint.shade : .clear, radius: 2, y: 2)
    }

    private var fold: LinearGradient {
        LinearGradient(colors: [Tokens.Tint.primary[scheme], Tokens.Tint.primaryFold[scheme]], startPoint: .topLeading, endPoint: .bottomTrailing)
    }
}

extension View {
    func facetsButton(prominent: Bool = false) -> some View {
        buttonStyle(FacetsButton(prominent: prominent))
    }

    func facetsRowButton() -> some View {
        buttonStyle(FacetsButton(prominent: true, fillsRow: true))
            .listRowInsets(EdgeInsets()).listRowSeparator(.hidden)
    }
}

let addMorphID = "add"

struct AddControl<Choices: View>: View {
    let morph: Namespace.ID
    let add: () -> Void
    @ViewBuilder let choices: Choices

    var body: some View {
        Menu(content: { choices }, label: { symbol }, primaryAction: add)
            .accessibilityLabel("Add")
            .accessibilityHint("Opens the sentence box.")
            .accessibilityActions { choices }
            .buttonStyle(.plain)
            .modifier(ControlSurface(prominent: true))
            .matchedTransitionSource(id: addMorphID, in: morph)
    }

    private var symbol: some View {
        Image(systemName: "plus")
            .font(Tokens.Typeface.screenTitle)
            .foregroundStyle(Tokens.Tint.onPrimary)
            .frame(width: Tokens.Size.floatingControl, height: Tokens.Size.floatingControl)
            .contentShape(Rectangle())
    }
}

struct StatePanel: View {
    let title: String
    let systemImage: String
    let message: String
    var action: (label: String, run: () -> Void)?

    var body: some View {
        ContentUnavailableView {
            Label { Text(title).font(Tokens.Typeface.screenTitle) } icon: { Image(systemName: systemImage) }
        } description: {
            Text(message).font(Tokens.Typeface.body)
        } actions: {
            if let action {
                Button(action.label, action: action.run).facetsButton(prominent: true)
            }
        }
    }
}

struct MorphsFrom: ViewModifier {
    let id: String
    let namespace: Namespace.ID
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    init(id: String, in namespace: Namespace.ID) {
        self.id = id
        self.namespace = namespace
    }

    func body(content: Content) -> some View {
        if reduceMotion {
            content
        } else {
            content.navigationTransition(.zoom(sourceID: id, in: namespace))
        }
    }
}
