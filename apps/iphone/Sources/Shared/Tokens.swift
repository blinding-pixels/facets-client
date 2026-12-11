import CoreText
import SwiftUI

enum Tokens {
    enum Spacing {
        static let tight: CGFloat = 8
        static let regular: CGFloat = 16
        static let loose: CGFloat = 24
    }

    enum Radius {
        static let control: CGFloat = 2
        static let panel: CGFloat = 8
    }

    enum Size {
        static let floatingControl: CGFloat = 56
        static let minimumHitTarget: CGFloat = 44
    }

    enum Typeface {
        static let bodyFamily = "Manrope"
        static let headingFamily = "Newsreader"
        static let screenTitle = serif(22, .title2)
        static let heading = serif(20, .title3)
        static let body = sans("Regular", 17, .body)
        static let emphasis = sans("Bold", 17, .body)
        static let action = sans("SemiBold", 17, .body)
        static let rowDetail = sans("Regular", 15, .subheadline)
        static let status = sans("Regular", 13, .footnote)

        static func code(_ style: Font.TextStyle) -> Font { .system(style, design: .monospaced) }

        @MainActor static func register() {
            CTFontManagerRegisterFontURLs((Bundle.main.urls(forResourcesWithExtension: "woff2", subdirectory: nil) ?? []) as CFArray, .process, true, nil)
            let bar = UINavigationBar.appearance()
            bar.largeTitleTextAttributes = title(34, .largeTitle)
            bar.titleTextAttributes = title(17, .headline)
        }

        private static let headingFace = "\(headingFamily)Roman-Bold"

        private static func serif(_ size: CGFloat, _ style: Font.TextStyle) -> Font {
            .custom(headingFace, size: size, relativeTo: style)
        }

        private static func sans(_ weight: String, _ size: CGFloat, _ style: Font.TextStyle) -> Font {
            .custom("\(bodyFamily)-\(weight)", size: size, relativeTo: style)
        }

        private static func title(_ size: CGFloat, _ style: UIFont.TextStyle) -> [NSAttributedString.Key: Any] {
            [.font: UIFontMetrics(forTextStyle: style).scaledFont(for: UIFont(name: headingFace, size: size) ?? .preferredFont(forTextStyle: style)),
             .foregroundColor: UIColor { UIColor(Tint.text[$0.userInterfaceStyle == .dark ? .dark : .light]) }]
        }
    }

    enum Tint {
        static let ground = paired(light: Palette.colorBg, dark: Palette.inkGround)
        static let card = paired(light: Palette.colorSurfaceLow, dark: Palette.inkCard)
        static let line = paired(light: Palette.colorSurfaceHighest, dark: Palette.inkLine)
        static let desk = paired(light: Palette.colorSurfaceHighest, dark: Palette.inkDesk)
        static let text = paired(light: Palette.colorText, dark: Palette.inkPaper)
        static let secondary = paired(light: Palette.colorTextSecondary, dark: Palette.inkSecondary)
        static let primary = paired(light: Palette.colorPrimary, dark: Palette.inkPomegranate)
        static let selected = paired(light: Palette.colorPrimary, dark: Palette.inkPaper)
        static let primaryContainer = paired(light: Palette.colorPrimaryContainer, dark: Palette.colorPrimary)
        static let primaryFold = paired(light: Palette.colorPrimaryFold, dark: Palette.colorPrimary)
        static let onPrimary = paired(light: Palette.colorOnPrimary, dark: Palette.inkPaper)
        static let refusal = paired(light: Palette.colorDanger, dark: Palette.inkPaper)
        static let border = paired(light: Palette.colorPrimary.opacity(0.08), dark: Palette.inkLine)
        static let shade = Palette.colorText.opacity(0.05)

        static func priority(_ word: String?) -> Color {
            switch word {
            case "urgent": Palette.colorDanger
            case "high": Palette.colorPrimary
            case "medium": Palette.facetOchre
            case "low": Palette.facetMoss
            default: .clear
            }
        }

        private static func paired(light: Color, dark: Color) -> Paired {
            Paired(light: light, dark: dark)
        }
    }

    struct Paired: ShapeStyle {
        let light: Color
        let dark: Color

        subscript(scheme: ColorScheme) -> Color {
            scheme == .dark ? dark : light
        }

        func resolve(in environment: EnvironmentValues) -> Color {
            self[environment.colorScheme]
        }
    }

    enum Palette {
        static let colorBg = rgb(252, 249, 242)
        static let colorSurfaceLow = rgb(246, 243, 236)
        static let colorSurfaceHighest = rgb(229, 226, 219)
        static let colorText = rgb(28, 28, 24)
        static let colorTextSecondary = rgb(85, 72, 60)
        static let colorPrimary = rgb(172, 0, 35)
        static let colorPrimaryContainer = rgb(210, 35, 55)
        static let colorPrimaryFold = rgb(190, 20, 45)
        static let colorOnPrimary = rgb(252, 249, 242)
        static let colorDanger = rgb(148, 20, 40)
        static let inkGround = rgb(24, 23, 21)
        static let inkDesk = rgb(19, 18, 16)
        static let inkCard = rgb(34, 32, 29)
        static let inkLine = rgb(52, 49, 45)
        static let inkPaper = rgb(240, 235, 224)
        static let inkSecondary = rgb(178, 169, 156)
        static let inkPomegranate = rgb(191, 54, 56)
        static let facetOchre = rgb(135, 98, 36)
        static let facetMoss = rgb(85, 105, 70)

        private static func rgb(_ red: Double, _ green: Double, _ blue: Double) -> Color {
            Color(.sRGB, red: red / 255, green: green / 255, blue: blue / 255)
        }
    }
}
