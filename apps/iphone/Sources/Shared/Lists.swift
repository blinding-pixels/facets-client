import SwiftUI

struct FacetsList<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        List { Group { content }.facetsRows() }
            .facetsGround()
    }
}

typealias FacetsForm = FacetsList

struct RowStack<Content: View>: View {
    var spacing: CGFloat?
    @ViewBuilder let content: Content
    @Environment(\.dynamicTypeSize) private var textSize

    var body: some View {
        let layout = textSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: spacing)) : AnyLayout(HStackLayout(spacing: spacing))
        layout { content }
    }
}

extension View {
    func facetsGround(_ ground: AnyShapeStyle = AnyShapeStyle(Tokens.Tint.ground)) -> some View {
        listStyle(.grouped)
            .contentMargins(.horizontal, Tokens.Spacing.regular, for: .scrollContent)
            .scrollContentBackground(.hidden)
            .background(ground, ignoresSafeAreaEdges: .all)
    }

    func inlineTitle(_ title: String) -> some View {
        navigationTitle(title).navigationBarTitleDisplayMode(.inline)
    }

    func facetsRows() -> some View {
        modifier(FacetsRows())
    }

    func facetsRow(highlighted: Bool, by opacity: Double) -> some View {
        listRowBackground(Rectangle().fill(highlighted ? AnyShapeStyle(Tokens.Tint.primary.opacity(opacity)) : AnyShapeStyle(Tokens.Tint.card)))
    }
}

private struct FacetsRows: ViewModifier {
    @Environment(\.colorScheme) private var scheme

    func body(content: Content) -> some View {
        content
            .listRowBackground(Rectangle().fill(Tokens.Tint.card))
            .listRowSeparatorTint(Tokens.Tint.line[scheme])
    }
}
