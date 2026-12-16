import SwiftUI
import UIKit

enum AppIconChoice: String, CaseIterable, Identifiable {
    case sunset
    case moon
    case utopia
    case reflection

    var id: Self { self }

    var alternateName: String? {
        switch self {
        case .sunset: nil
        case .moon: "AppIcon-Moon"
        case .utopia: "AppIcon-U"
        case .reflection: "AppIcon-UReflected"
        }
    }

    var title: String {
        switch self {
        case .sunset: "Sunset"
        case .moon: "Moon"
        case .utopia: "Utopia"
        case .reflection: "Reflection"
        }
    }

    var previewImage: String {
        switch self {
        case .sunset: "AppIconPreview-Sunset"
        case .moon: "AppIconPreview-Moon"
        case .utopia: "AppIconPreview-U"
        case .reflection: "AppIconPreview-UReflected"
        }
    }

    init(alternateName: String?) {
        self = Self.allCases.first { $0.alternateName == alternateName } ?? .sunset
    }
}

struct SettingsScreen: View {
    @Environment(\.dismiss) private var dismiss
    @State private var icon = AppIconChoice.sunset
    @State private var iconError: String?

    private var canChangeIcon: Bool { UIApplication.shared.supportsAlternateIcons }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Picker("App Icon", selection: $icon) {
                        ForEach(AppIconChoice.allCases) { choice in
                            AppIconRow(choice: choice)
                                .tag(choice)
                        }
                    }
                    .pickerStyle(.inline)
                    .labelsHidden()
                    .disabled(!canChangeIcon)
                } header: {
                    Text("App Icon")
                } footer: {
                    if let iconError {
                        Text(iconError)
                            .foregroundStyle(Tokens.danger)
                    } else if !canChangeIcon {
                        Text("This device cannot change the icon of the app.")
                    }
                }
            }
            .navigationTitle("Settings")
            .toolbarTitleDisplayMode(.inlineLarge)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(role: .close) { dismiss() }
                }
            }
            .onAppear {
                icon = AppIconChoice(alternateName: UIApplication.shared.alternateIconName)
            }
            .onChange(of: icon) { previous, chosen in
                apply(chosen, revertingTo: previous)
            }
        }
    }

    private func apply(_ chosen: AppIconChoice, revertingTo previous: AppIconChoice) {
        guard chosen.alternateName != UIApplication.shared.alternateIconName else { return }
        iconError = nil
        Task {
            do {
                try await UIApplication.shared.setAlternateIconName(chosen.alternateName)
            } catch {
                icon = previous
                iconError = "The icon did not change: \(error.localizedDescription)"
            }
        }
    }
}

struct AppIconRow: View {
    let choice: AppIconChoice

    @ScaledMetric(relativeTo: .body) private var size: CGFloat = 60

    var body: some View {
        HStack(spacing: 16) {
            Image(choice.previewImage)
                .resizable()
                .interpolation(.high)
                .frame(width: size, height: size)
                .clipShape(.rect(cornerRadius: size * 0.2237, style: .continuous))
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(choice.title)
                    .foregroundStyle(Tokens.ink)
                if choice == .sunset {
                    Text("Default")
                        .font(.subheadline)
                        .foregroundStyle(Tokens.muted)
                }
            }
        }
        .padding(.vertical, 4)
        .accessibilityElement(children: .combine)
    }
}

#if DEBUG
#Preview("Settings") {
    SettingsScreen()
}

#Preview("Settings · Dark") {
    SettingsScreen()
        .preferredColorScheme(.dark)
}

#Preview("Settings · Largest text") {
    SettingsScreen()
        .dynamicTypeSize(.accessibility3)
}
#endif
