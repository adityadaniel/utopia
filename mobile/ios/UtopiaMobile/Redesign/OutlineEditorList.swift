import SwiftUI

struct OutlineEditorList<Header: View, Footer: View>: View {
    @Environment(GraphStore.self) private var store
    @AppStorage("utopia.showIndentGuides") private var showIndentGuides = true
    @AppStorage("utopia.compactDensity") private var compactDensity = false
    @AppStorage("utopia.dimCompletedTodos") private var dimCompletedTodos = true

    let pageID: String
    let blocks: [BlockNode]
    let highlightBlockID: UUID?
    let emptyMessage: String
    let addPlaceholder: String
    @Binding var editingBlockID: UUID?
    let onOpenPageTitle: (String) -> Void
    let onFocusBlock: (UUID) -> Void
    let onAddBlock: () -> UUID
    @ViewBuilder let header: () -> Header
    @ViewBuilder let footer: () -> Footer

    @State private var link = LinkTyping()
    @State private var keyboardBlockID: UUID?
    @State private var emptiedBlockID: UUID?
    @State private var datePickerBlockID: UUID?
    @State private var taskDateRequest: TaskDateRequest?
    @State private var swipeFeedback = false

    private var visibleItems: [VisibleBlockItem] {
        store.visibleBlocks(in: blocks)
    }

    private var activeBlock: BlockNode? {
        guard let id = editingBlockID else { return nil }
        return store.page(id: pageID)?.blocks.first { $0.id == id }
    }

    private var activeSuggestions: [LinkSuggestion] {
        guard let activeBlock else { return [] }
        return store.suggestions(for: activeBlock.text)
    }

    var body: some View {
        ScrollViewReader { proxy in
            List {
                header()
                    .listRowSeparator(.hidden)
                    .listRowInsets(EdgeInsets())
                    .listRowBackground(Color.clear)

                if visibleItems.isEmpty {
                    VStack(spacing: 12) {
                        Text(emptyMessage)
                            .font(.subheadline)
                            .foregroundStyle(RedesignTheme.inkSecondary)
                        Button {
                            let id = onAddBlock()
                            withAnimation(.spring) {
                                editingBlockID = id
                            }
                        } label: {
                            Label(addPlaceholder, systemImage: "plus")
                                .font(.subheadline.weight(.medium))
                                .padding(.horizontal, 16)
                                .padding(.vertical, 10)
                        }
                        .buttonStyle(.bordered)
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 48)
                    .listRowSeparator(.hidden)
                    .listRowBackground(Color.clear)
                } else {
                    ForEach(visibleItems) { item in
                        BlockRowView(
                            item: item,
                            isEditing: editingBlockID == item.block.id,
                            showsEditor: editingBlockID == item.block.id
                                || editingBlockID != nil && keyboardBlockID == item.block.id,
                            link: link,
                            text: Binding(
                                get: { store.blockText(pageID: pageID, blockID: item.block.id) ?? item.block.text },
                                set: { store.updateBlockText(pageID: pageID, blockID: item.block.id, text: $0) }
                            ),
                            showIndentGuides: showIndentGuides,
                            isCompact: compactDensity,
                            isDimCompleted: dimCompletedTodos,
                            isHighlighted: highlightBlockID == item.block.id,
                            onTapToEdit: {
                                editingBlockID = item.block.id
                            },
                            onBeginEditing: {
                                keyboardBlockID = item.block.id
                                removeEmptiedBlock()
                            },
                            onEditDate: { field in
                                taskDateRequest = TaskDateRequest(pageID: pageID, block: item.block, field: field)
                            },
                            onToggleTodo: {
                                withAnimation(.spring(duration: 0.25, bounce: 0.2)) {
                                    store.toggleTodo(pageID: pageID, blockID: item.block.id)
                                }
                            },
                            onToggleCollapse: {
                                withAnimation(.spring(duration: 0.28, bounce: 0.15)) {
                                    store.toggleCollapse(pageID: pageID, blockID: item.block.id)
                                }
                            },
                            onReturn: {
                                let newID = store.insertSibling(pageID: pageID, after: item.block.id)
                                withAnimation(.spring(duration: 0.2)) {
                                    editingBlockID = newID
                                }
                            },
                            onDeleteAtStart: {
                                if store.canOutdent(pageID: pageID, blockID: item.block.id) {
                                    _ = withAnimation(.spring(duration: 0.2)) {
                                        store.outdent(pageID: pageID, blockID: item.block.id)
                                    }
                                } else if item.block.text.trimmingCharacters(in: .whitespaces).isEmpty, !item.hasChildren {
                                    let items = visibleItems
                                    let at = items.firstIndex { $0.id == item.id } ?? 0
                                    let next = at > 0 ? items[at - 1] : items.dropFirst().first
                                    emptiedBlockID = item.id
                                    editingBlockID = next?.id
                                }
                            },
                            onFocusBlock: {
                                editingBlockID = nil
                                onFocusBlock(item.block.id)
                            },
                            onAddChild: {
                                let childID = store.appendChild(to: pageID, parentID: item.block.id)
                                withAnimation(.spring(duration: 0.2)) {
                                    editingBlockID = childID
                                }
                            },
                            onIndent: {
                                swipeFeedback.toggle()
                                _ = withAnimation(.spring(duration: 0.25, bounce: 0.15)) {
                                    store.indent(pageID: pageID, blockID: item.block.id)
                                }
                            },
                            onOutdent: {
                                swipeFeedback.toggle()
                                _ = withAnimation(.spring(duration: 0.25, bounce: 0.15)) {
                                    store.outdent(pageID: pageID, blockID: item.block.id)
                                }
                            },
                            onMoveUp: {
                                withAnimation(.spring(duration: 0.25)) {
                                    store.moveUp(pageID: pageID, blockID: item.block.id)
                                }
                            },
                            onMoveDown: {
                                withAnimation(.spring(duration: 0.25)) {
                                    store.moveDown(pageID: pageID, blockID: item.block.id)
                                }
                            },
                            onSetKind: { kind in
                                withAnimation(.spring(duration: 0.2)) {
                                    store.setBlockKind(pageID: pageID, blockID: item.block.id, kind: kind)
                                }
                            },
                            onDelete: {
                                withAnimation(.spring(duration: 0.25)) {
                                    if editingBlockID == item.block.id { editingBlockID = nil }
                                    _ = store.deleteBlock(pageID: pageID, blockID: item.block.id)
                                }
                            }
                        )
                        .id(item.block.id)
                        .listRowSeparator(.hidden)
                        .listRowInsets(EdgeInsets())
                        .listRowBackground(Color.clear)
                        .swipeActions(edge: .leading, allowsFullSwipe: true) {
                            if store.canIndent(pageID: pageID, blockID: item.block.id) {
                                Button {
                                    swipeFeedback.toggle()
                                    _ = withAnimation(.spring(duration: 0.25)) {
                                        store.indent(pageID: pageID, blockID: item.block.id)
                                    }
                                } label: {
                                    Label("Indent", systemImage: "increase.indent")
                                }
                                .tint(RedesignTheme.accent)
                            }
                        }
                        .swipeActions(edge: .trailing, allowsFullSwipe: false) {
                            Button(role: .destructive) {
                                withAnimation(.spring(duration: 0.25)) {
                                    if editingBlockID == item.block.id { editingBlockID = nil }
                                    _ = store.deleteBlock(pageID: pageID, blockID: item.block.id)
                                }
                            } label: {
                                Label("Delete", systemImage: "trash")
                            }
                            if store.canOutdent(pageID: pageID, blockID: item.block.id) {
                                Button {
                                    swipeFeedback.toggle()
                                    _ = withAnimation(.spring(duration: 0.25)) {
                                        store.outdent(pageID: pageID, blockID: item.block.id)
                                    }
                                } label: {
                                    Label("Outdent", systemImage: "decrease.indent")
                                }
                                .tint(Color(uiColor: .systemIndigo))
                            }
                            Button {
                                editingBlockID = nil
                                onFocusBlock(item.block.id)
                            } label: {
                                Label("Focus", systemImage: "arrow.up.left.and.arrow.down.right")
                            }
                            .tint(Color(uiColor: .systemGray))
                        }
                    }

                    Button {
                        let newID = onAddBlock()
                        withAnimation(.spring(duration: 0.2)) {
                            editingBlockID = newID
                        }
                    } label: {
                        HStack(spacing: 8) {
                            Image(systemName: "plus")
                                .font(.footnote.weight(.medium))
                                .frame(width: 28, height: 28)
                            Text(addPlaceholder)
                                .font(.body)
                            Spacer()
                        }
                        .foregroundStyle(RedesignTheme.inkTertiary)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 8)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .listRowSeparator(.hidden)
                    .listRowInsets(EdgeInsets())
                    .listRowBackground(Color.clear)
                }

                footer()
                    .listRowSeparator(.hidden)
                    .listRowInsets(EdgeInsets())
                    .listRowBackground(Color.clear)

                Color.clear
                    .frame(height: 110)
                    .listRowSeparator(.hidden)
                    .listRowBackground(Color.clear)
            }
            .listStyle(.plain)
            .environment(\.defaultMinListRowHeight, 24)
            .scrollDismissesKeyboard(.interactively)
            .sensoryFeedback(.impact(weight: .light), trigger: swipeFeedback)
            .environment(\.openURL, OpenURLAction { url in
                if let title = MockLinkURL.parseTitle(from: url) {
                    editingBlockID = nil
                    onOpenPageTitle(title)
                    return .handled
                }
                return .systemAction
            })
            .overlay {
                LinkPanel(link: link)
            }
            .safeAreaInset(edge: .bottom, spacing: 0) {
                if let active = activeBlock {
                    EditorAccessoryBar(
                        canOutdent: store.canOutdent(pageID: pageID, blockID: active.id),
                        canIndent: store.canIndent(pageID: pageID, blockID: active.id),
                        canMoveUp: store.canMoveUp(pageID: pageID, blockID: active.id),
                        canMoveDown: store.canMoveDown(pageID: pageID, blockID: active.id),
                        currentKind: active.kind,
                        link: link,
                        suggestions: activeSuggestions,
                        onOutdent: {
                            swipeFeedback.toggle()
                            _ = withAnimation(.spring(duration: 0.22)) {
                                store.outdent(pageID: pageID, blockID: active.id)
                            }
                        },
                        onIndent: {
                            swipeFeedback.toggle()
                            _ = withAnimation(.spring(duration: 0.22)) {
                                store.indent(pageID: pageID, blockID: active.id)
                            }
                        },
                        onMoveUp: {
                            withAnimation(.spring(duration: 0.22)) {
                                store.moveUp(pageID: pageID, blockID: active.id)
                            }
                        },
                        onMoveDown: {
                            withAnimation(.spring(duration: 0.22)) {
                                store.moveDown(pageID: pageID, blockID: active.id)
                            }
                        },
                        onSelectKind: { kind in
                            withAnimation(.spring(duration: 0.2)) {
                                store.setBlockKind(pageID: pageID, blockID: active.id, kind: kind)
                            }
                        },
                        onLink: link.open,
                        onDate: {
                            if active.kind == .todo {
                                taskDateRequest = TaskDateRequest(pageID: pageID, block: active, field: .schedule)
                            } else {
                                datePickerBlockID = active.id
                            }
                        },
                        onDeadline: {
                            taskDateRequest = TaskDateRequest(pageID: pageID, block: active, field: .deadline)
                        },
                        onAcceptSuggestion: { chip in
                            let updated = store.applySuggestion(chip, to: active.text)
                            store.updateBlockText(pageID: pageID, blockID: active.id, text: updated)
                        },
                        onDismissKeyboard: {
                            editingBlockID = nil
                        }
                    )
                    .transition(.move(edge: .bottom).combined(with: .opacity))
                }
            }
            .onChange(of: editingBlockID) { _, id in
                guard let id else {
                    keyboardBlockID = nil
                    removeEmptiedBlock()
                    return
                }
                withAnimation(.spring(duration: 0.25)) {
                    proxy.scrollTo(id)
                }
            }
            .onAppear {
                link.store = store
                if let highlightBlockID {
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) {
                        withAnimation(.spring) {
                            proxy.scrollTo(highlightBlockID, anchor: .center)
                        }
                    }
                }
            }
            .sheet(item: $taskDateRequest) { request in
                TaskDateSheet(request: request)
            }
            .sheet(isPresented: Binding(
                get: { datePickerBlockID != nil },
                set: { if !$0 { datePickerBlockID = nil } }
            )) {
                DateInsertSheet { date in
                    let dateTitle = store.registerDay(date)
                    if let id = datePickerBlockID,
                       let block = store.page(id: pageID)?.blocks.first(where: { $0.id == id }) {
                        let sep = block.text.isEmpty || block.text.hasSuffix(" ") ? "" : " "
                        store.updateBlockText(pageID: pageID, blockID: id, text: block.text + "\(sep)[[\(dateTitle)]] ")
                    }
                    datePickerBlockID = nil
                }
                .presentationDetents([.medium])
            }
        }
        .animation(.spring(duration: 0.25, bounce: 0.12), value: editingBlockID)
    }

    private func removeEmptiedBlock() {
        guard let id = emptiedBlockID, id != editingBlockID else { return }
        emptiedBlockID = nil
        withAnimation(.spring(duration: 0.2)) {
            _ = store.deleteBlock(pageID: pageID, blockID: id, recordUndo: false)
        }
    }
}
