import SwiftUI
import UIKit

struct GlassShape: Equatable {
    var panel: CGRect
    var radius: CGFloat
    var drop: CGPoint
    var openness: CGFloat

    static let dropRadius: CGFloat = 9
    static let reach: CGFloat = 28

    var current: CGRect {
        let start = CGRect(
            x: drop.x - Self.dropRadius, y: drop.y - Self.dropRadius,
            width: Self.dropRadius * 2, height: Self.dropRadius * 2
        )
        func between(_ from: CGFloat, _ to: CGFloat) -> CGFloat { from + (to - from) * openness }
        return CGRect(
            x: between(start.minX, panel.minX), y: between(start.minY, panel.minY),
            width: between(start.width, panel.width), height: between(start.height, panel.height)
        )
    }
}

struct GlassPane: UIViewRepresentable {
    let shape: GlassShape
    let source: UIView?
    let stamp: Int
    let isOpaque: Bool

    func makeUIView(context: Context) -> GlassSurface {
        GlassSurface()
    }

    func updateUIView(_ surface: GlassSurface, context: Context) {
        surface.source = source
        surface.shape = shape
        surface.showsPlainFill = isOpaque
        if surface.stamp != stamp {
            surface.stamp = stamp
            surface.capture()
        }
        surface.render()
    }
}

final class GlassSurface: UIView {
    weak var source: UIView?
    var shape = GlassShape(panel: .zero, radius: 0, drop: .zero, openness: 0)
    var stamp = -1
    var showsPlainFill = false

    private var backdrops: [GlassBackdrop] = []
    private var current = 0
    private var hasPicture = false

    override class var layerClass: AnyClass { CAMetalLayer.self }

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
        isAccessibilityElement = false
        accessibilityElementsHidden = true
        guard let layer = layer as? CAMetalLayer else { return }
        layer.device = GlassRenderer.shared.device
        layer.pixelFormat = .bgra8Unorm
        layer.isOpaque = false
        layer.presentsWithTransaction = true
        layer.colorspace = CGColorSpace(name: CGColorSpace.sRGB)
    }

    required init?(coder: NSCoder) { nil }

    override func layoutSubviews() {
        super.layoutSubviews()
        guard let layer = layer as? CAMetalLayer, bounds.width > 0, bounds.height > 0 else { return }
        let scale = traitCollection.displayScale
        let size = CGSize(width: bounds.width * scale, height: bounds.height * scale)
        guard layer.drawableSize != size else { return }
        layer.contentsScale = scale
        layer.drawableSize = size
        backdrops = []
        capture()
        render()
    }

    func capture() {
        let scale = GlassRenderer.captureScale
        let width = Int(bounds.width * scale), height = Int(bounds.height * scale)
        guard width > 0, height > 0, window != nil else { return }
        if backdrops.isEmpty {
            backdrops = (0..<2).compactMap { _ in GlassRenderer.shared.makeBackdrop(width: width, height: height) }
        }
        guard !backdrops.isEmpty, let space = CGColorSpace(name: CGColorSpace.sRGB),
              let context = CGContext(
                  data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4, space: space,
                  bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue
              ) else { return }
        context.translateBy(x: 0, y: CGFloat(height))
        context.scaleBy(x: scale, y: -scale)
        context.setFillColor(UIColor(RedesignTheme.background).resolvedColor(with: traitCollection).cgColor)
        context.fill(bounds)
        if let source, source.window === window {
            let origin = convert(source.bounds.origin, from: source)
            UIGraphicsPushContext(context)
            source.drawHierarchy(in: CGRect(origin: origin, size: source.bounds.size), afterScreenUpdates: false)
            UIGraphicsPopContext()
        }
        guard let pixels = context.data else { return }
        current = (current + 1) % backdrops.count
        backdrops[current].sharp.replace(
            region: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0, withBytes: pixels, bytesPerRow: width * 4
        )
        GlassRenderer.shared.soften(backdrops[current])
        hasPicture = true
    }

    func render() {
        guard hasPicture, backdrops.indices.contains(current), let layer = layer as? CAMetalLayer,
              layer.drawableSize.width > 0 else { return }
        let panel = shape.current
        let closed = Float(max(0, 1 - shape.openness))
        var uniforms = GlassUniforms()
        uniforms.size = SIMD2(Float(bounds.width), Float(bounds.height))
        uniforms.panelCentre = SIMD2(Float(panel.midX), Float(panel.midY))
        uniforms.panelHalf = SIMD2(Float(panel.width / 2), Float(panel.height / 2))
        uniforms.panelRadius = Float(shape.radius)
        uniforms.dropCentre = SIMD2(Float(shape.drop.x), Float(shape.drop.y))
        uniforms.dropRadius = Float(GlassShape.dropRadius) * closed
        uniforms.melt = Float(GlassShape.reach) * closed
        uniforms.dark = traitCollection.userInterfaceStyle == .dark ? 1 : 0
        uniforms.tint = components(RedesignTheme.panelTint, alpha: showsPlainFill ? 1 : 0.62)
        uniforms.edge = components(RedesignTheme.opaqueSeparator, alpha: showsPlainFill ? 1 : 0)
        GlassRenderer.shared.draw(uniforms, over: backdrops[current], in: layer)
    }

    private func components(_ color: Color, alpha: Float) -> SIMD4<Float> {
        var (red, green, blue): (CGFloat, CGFloat, CGFloat) = (0, 0, 0)
        UIColor(color).resolvedColor(with: traitCollection).getRed(&red, green: &green, blue: &blue, alpha: nil)
        return SIMD4(Float(red), Float(green), Float(blue), alpha)
    }
}
