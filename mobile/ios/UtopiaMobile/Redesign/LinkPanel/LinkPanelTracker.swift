import SwiftUI
import UIKit

struct LinkPanelPlace: Equatable {
    var line: CGRect
    var stamp: Int
}

struct LinkPanelTracker: UIViewRepresentable {
    let link: LinkTyping
    @Binding var place: LinkPanelPlace?

    func makeUIView(context: Context) -> LinkPanelProbe {
        LinkPanelProbe()
    }

    func updateUIView(_ probe: LinkPanelProbe, context: Context) {
        probe.link = link
        probe.onMove = { place = $0 }
    }
}

final class LinkPanelProbe: UIView {
    weak var link: LinkTyping?
    var onMove: ((LinkPanelPlace) -> Void)?

    private struct Sight: Equatable {
        var line: CGRect
        var offset: CGPoint
        var style: UIUserInterfaceStyle
    }

    private var ticker: CADisplayLink?
    private var sight: Sight?
    private var isStale = false
    private var stamp = 0
    private var looksSincePicture = 0

    private static let looksPerPicture = 3

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
        accessibilityElementsHidden = true
    }

    required init?(coder: NSCoder) { nil }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        ticker?.invalidate()
        ticker = nil
        guard window != nil else { return }
        let ticker = CADisplayLink(target: self, selector: #selector(look))
        ticker.preferredFrameRateRange = CAFrameRateRange(minimum: 30, maximum: 60, preferred: 60)
        ticker.add(to: .main, forMode: .common)
        self.ticker = ticker
    }

    @objc private func look() {
        guard let link, let line = link.line(in: self) else { return }
        looksSincePicture += 1
        let bottom = min(line.maxY, bounds.maxY)
        let next = Sight(
            line: CGRect(x: line.minX, y: bottom - line.height, width: 1, height: line.height),
            offset: link.list?.contentOffset ?? .zero, style: traitCollection.userInterfaceStyle
        )
        let moved = next != sight
        let takesPicture = isStale && looksSincePicture >= Self.looksPerPicture
        if takesPicture {
            stamp += 1
            looksSincePicture = 0
        }
        if moved || takesPicture { onMove?(LinkPanelPlace(line: next.line, stamp: stamp)) }
        isStale = moved || (isStale && !takesPicture)
        sight = next
    }
}
