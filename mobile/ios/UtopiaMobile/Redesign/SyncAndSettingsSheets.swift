import SwiftUI
import UIKit

struct RedesignSettingsSheet: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss

    @AppStorage("utopia.showIndentGuides") private var showIndentGuides = true
    @AppStorage("utopia.compactDensity") private var compactDensity = false
    @AppStorage("utopia.dimCompletedTodos") private var dimCompletedTodos = true

    @State private var icon = AppIconChoice.sunset
    @State private var iconError: String?
    @State private var showingSync = false

    private var canChangeIcon: Bool { UIApplication.shared.supportsAlternateIcons }

    var body: some View {
        NavigationStack {
            Form {
                Section("Editor") {
                    Toggle("Indent Guides", isOn: $showIndentGuides)
                    Toggle("Compact Spacing", isOn: $compactDensity)
                    Toggle("Dim Completed To-dos", isOn: $dimCompletedTodos)
                }

                Section("Graph") {
                    Button {
                        showingSync = true
                    } label: {
                        HStack {
                            Label("Sync", systemImage: "arrow.trianglehead.2.clockwise.rotate.90")
                                .foregroundStyle(RedesignTheme.ink)
                            Spacer()
                            Text(model.syncState.text)
                                .font(.subheadline)
                                .foregroundStyle(RedesignTheme.inkSecondary)
                            Image(systemName: "chevron.right")
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(RedesignTheme.inkTertiary)
                        }
                    }
                    .buttonStyle(.plain)
                }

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
                            .foregroundStyle(RedesignTheme.danger)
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
            .sheet(isPresented: $showingSync) {
                SyncSettingsScreen()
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

#if DEBUG
#Preview("Settings") {
    RedesignSettingsSheet().environment(AppModel.preview())
}
#endif
