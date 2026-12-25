import SwiftUI
import UIKit

struct OutlinerTextInput: UIViewRepresentable {
    @Binding var text: String
    let isFocused: Bool
    let keepsKeyboard: Bool
    let font: UIFont
    let textColor: Color
    let link: LinkTyping?
    let onReturn: () -> Void
    let onDeleteAtStart: () -> Void
    let onBeginEditing: () -> Void

    func makeCoordinator() -> Coordinator {
        Coordinator(self)
    }

    func makeUIView(context: Context) -> OutlinerUITextView {
        let view = OutlinerUITextView()
        view.delegate = context.coordinator
        view.backgroundColor = .clear
        view.isScrollEnabled = false
        view.textContainerInset = .zero
        view.textContainer.lineFragmentPadding = 0
        view.adjustsFontForContentSizeCategory = true
        view.font = font
        view.textColor = UIColor(textColor)
        view.tintColor = UIColor(RedesignTheme.accent)
        view.returnKeyType = .next
        view.inlinePredictionType = .no
        view.autocapitalizationType = .sentences
        view.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        view.setContentHuggingPriority(.defaultLow, for: .horizontal)
        view.onDeleteAtStart = {
            context.coordinator.parent.onDeleteAtStart()
        }
        view.onEnterWindow = { [weak view] in
            guard let view else { return }
            context.coordinator.takeFocus(view)
        }
        view.text = text
        context.coordinator.colourLinks(in: view)
        return view
    }

    func updateUIView(_ uiView: OutlinerUITextView, context: Context) {
        let coordinator = context.coordinator
        let old = coordinator.parent
        coordinator.parent = self
        var restyle = false
        if uiView.text != text && uiView.markedTextRange == nil {
            let caret = Self.carry(uiView.selectedRange.location, from: uiView.text, to: text)
            uiView.text = text
            uiView.selectedRange = NSRange(location: caret, length: 0)
            uiView.invalidateIntrinsicContentSize()
            restyle = true
        }
        if old.font != font {
            uiView.font = font
            restyle = true
        }
        if old.textColor != textColor {
            uiView.textColor = UIColor(textColor)
            restyle = true
        }
        if restyle { coordinator.colourLinks(in: uiView) }
        if isFocused {
            coordinator.takeFocus(uiView)
        } else if !keepsKeyboard && uiView.isFirstResponder {
            DispatchQueue.main.async {
                let parent = coordinator.parent
                if !parent.isFocused && !parent.keepsKeyboard && uiView.isFirstResponder {
                    uiView.resignFirstResponder()
                }
            }
        }
    }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView: OutlinerUITextView, context: Context) -> CGSize? {
        let width = proposal.width ?? uiView.bounds.width
        guard width > 0 else { return nil }
        let fitted = uiView.sizeThatFits(CGSize(width: width, height: .greatestFiniteMagnitude))
        let minHeight = ceil(font.lineHeight)
        return CGSize(width: width, height: max(minHeight, ceil(fitted.height)))
    }

    static func carry(_ caret: Int, from old: String, to new: String) -> Int {
        let (old, new) = (old as NSString, new as NSString)
        if caret == old.length { return new.length }
        if caret <= new.length, old.substring(to: caret) == new.substring(to: caret) { return caret }
        let tail = old.length - caret
        if tail <= new.length, old.substring(from: caret) == new.substring(from: new.length - tail) {
            return new.length - tail
        }
        return min(caret, new.length)
    }

    @MainActor
    final class Coordinator: NSObject, UITextViewDelegate {
        var parent: OutlinerTextInput
        private var hasColour = false

        init(_ parent: OutlinerTextInput) {
            self.parent = parent
        }

        func takeFocus(_ view: OutlinerUITextView) {
            guard parent.isFocused, !view.isFirstResponder, view.window != nil else { return }
            DispatchQueue.main.async { [self] in
                guard parent.isFocused, !view.isFirstResponder, view.window != nil else { return }
                view.becomeFirstResponder()
                view.selectedRange = NSRange(location: (view.text as NSString).length, length: 0)
            }
        }

        func colourLinks(in view: UITextView) {
            guard view.markedTextRange == nil else { return }
            let parts = parent.link == nil ? [] : editorParts(text: view.text).filter {
                $0.kind == .page || $0.kind == .tag || $0.kind == .link
            }
            guard hasColour || !parts.isEmpty else { return }
            hasColour = !parts.isEmpty
            let plain: [NSAttributedString.Key: Any] = [
                .font: parent.font, .foregroundColor: UIColor(parent.textColor),
            ]
            let storage = view.textStorage
            storage.beginEditing()
            storage.setAttributes(plain, range: NSRange(location: 0, length: storage.length))
            for part in parts {
                guard let start = part.start.map(Int.init), let end = part.end.map(Int.init),
                      start < end, end <= storage.length else { continue }
                let range = NSRange(location: start, length: end - start)
                storage.addAttribute(.foregroundColor, value: UIColor(RedesignTheme.accent), range: range)
                if part.kind == .page {
                    for edge in [start, end - 2] {
                        storage.addAttribute(
                            .foregroundColor, value: UIColor(RedesignTheme.inkTertiary),
                            range: NSRange(location: edge, length: 2)
                        )
                    }
                }
            }
            storage.endEditing()
            view.typingAttributes = plain
        }

        func textViewDidBeginEditing(_ textView: UITextView) {
            parent.onBeginEditing()
            parent.link?.follow(textView)
        }

        func textViewDidEndEditing(_ textView: UITextView) {
            parent.link?.stop(textView)
        }

        func textViewDidChange(_ textView: UITextView) {
            parent.text = textView.text
            colourLinks(in: textView)
            textView.invalidateIntrinsicContentSize()
            parent.link?.follow(textView)
        }

        func textViewDidChangeSelection(_ textView: UITextView) {
            guard textView.isFirstResponder else { return }
            parent.link?.follow(textView)
        }

        func textView(
            _ textView: UITextView,
            shouldChangeTextIn range: NSRange,
            replacementText replacement: String
        ) -> Bool {
            guard replacement == "\n" else { return true }
            if parent.link?.chooseFirst() != true { parent.onReturn() }
            return false
        }
    }
}

final class OutlinerUITextView: UITextView {
    var onDeleteAtStart: (() -> Void)?
    var onEnterWindow: (() -> Void)?

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window != nil { onEnterWindow?() }
    }

    override func deleteBackward() {
        if selectedRange.location == 0 && selectedRange.length == 0 {
            onDeleteAtStart?()
            return
        }
        super.deleteBackward()
    }
}
