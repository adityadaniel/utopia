import SwiftUI
import UIKit

enum RedesignTheme {
    static let accent = Tokens.link
    static let accentTint = Tokens.linkTint

    static let background = Color(uiColor: .systemBackground)
    static let groupedBackground = Color(uiColor: .systemGroupedBackground)
    static let secondarySurface = Color(uiColor: .secondarySystemBackground)
    static let tertiaryFill = Color(uiColor: .tertiarySystemFill)
    static let panelTint = Color(uiColor: .tertiarySystemBackground)
    static let separator = Color(uiColor: .separator)
    static let opaqueSeparator = Color(uiColor: .opaqueSeparator)

    static let ink = Color(uiColor: .label)
    static let inkSecondary = Color(uiColor: .secondaryLabel)
    static let inkTertiary = Color(uiColor: .tertiaryLabel)
    static let placeholder = Color(uiColor: .placeholderText)
    static let bullet = Color(uiColor: .systemGray2)
    static let indentGuide = Color(uiColor: .separator).opacity(0.45)

    static let highlight = Color(uiColor: .systemYellow).opacity(0.3)

    static let success = Color(uiColor: .systemGreen)
    static let warning = Color(uiColor: .systemOrange)
    static let danger = Color(uiColor: .systemRed)

    static let minTouchTarget: CGFloat = 44
    static let indentStep: CGFloat = 20
    static let maxVisualDepth = 8

    static func visualDepth(_ depth: Int) -> Int {
        min(max(0, depth), maxVisualDepth)
    }
}
