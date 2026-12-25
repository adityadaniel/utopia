import SwiftUI
import UIKit

struct OutlinerTextInput: UIViewRepresentable {
    @Binding var text: String
    let isFocused: Bool
    let font: UIFont
    let textColor: UIColor
    let placeholder: String
    let onReturn: () -> Void
    let onDeleteAtStart: () -> Void
    let onTriggerLink: () -> Void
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
        view.textColor = textColor
        view.tintColor = UIColor(RedesignTheme.accent)
        view.returnKeyType = .next
        view.autocapitalizationType = .sentences
        view.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        view.setContentHuggingPriority(.defaultLow, for: .horizontal)
        view.onDeleteAtStart = {
            context.coordinator.parent.onDeleteAtStart()
        }
        view.text = text
        return view
    }

    func updateUIView(_ uiView: OutlinerUITextView, context: Context) {
        context.coordinator.parent = self
        if uiView.text != text && uiView.markedTextRange == nil {
            let saved = uiView.selectedRange
            uiView.text = text
            let maxLen = (text as NSString).length
            uiView.selectedRange = NSRange(location: min(saved.location, maxLen), length: 0)
            uiView.invalidateIntrinsicContentSize()
        }
        if uiView.font != font {
            uiView.font = font
        }
        uiView.textColor = textColor
        if isFocused && !uiView.isFirstResponder && uiView.window != nil {
            DispatchQueue.main.async {
                if context.coordinator.parent.isFocused && !uiView.isFirstResponder {
                    uiView.becomeFirstResponder()
                    let end = (uiView.text as NSString).length
                    uiView.selectedRange = NSRange(location: end, length: 0)
                }
            }
        } else if !isFocused && uiView.isFirstResponder {
            DispatchQueue.main.async {
                if !context.coordinator.parent.isFocused && uiView.isFirstResponder {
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

    final class Coordinator: NSObject, UITextViewDelegate {
        var parent: OutlinerTextInput

        init(_ parent: OutlinerTextInput) {
            self.parent = parent
        }

        func textViewDidBeginEditing(_ textView: UITextView) {
            parent.onBeginEditing()
        }

        func textViewDidChange(_ textView: UITextView) {
            parent.text = textView.text
            textView.invalidateIntrinsicContentSize()
        }

        func textView(
            _ textView: UITextView,
            shouldChangeTextIn range: NSRange,
            replacementText replacement: String
        ) -> Bool {
            if replacement == "\n" {
                parent.onReturn()
                return false
            }
            let ns = textView.text as NSString
            if replacement == "[" && range.location > 0 {
                let prev = ns.substring(with: NSRange(location: range.location - 1, length: 1))
                if prev == "[" {
                    let cleaned = ns.replacingCharacters(in: NSRange(location: range.location - 1, length: 1), with: "")
                    textView.text = cleaned
                    textView.selectedRange = NSRange(location: max(0, range.location - 1), length: 0)
                    parent.text = cleaned
                    parent.onTriggerLink()
                    return false
                }
            }
            if replacement == "#" {
                let atBoundary = range.location == 0 || ns.substring(with: NSRange(location: range.location - 1, length: 1)).trimmingCharacters(in: .whitespaces).isEmpty
                if atBoundary {
                    parent.onTriggerLink()
                    return false
                }
            }
            return true
        }
    }
}

final class OutlinerUITextView: UITextView {
    var onDeleteAtStart: (() -> Void)?

    override func deleteBackward() {
        if selectedRange.location == 0 && selectedRange.length == 0 {
            onDeleteAtStart?()
            return
        }
        super.deleteBackward()
    }
}
