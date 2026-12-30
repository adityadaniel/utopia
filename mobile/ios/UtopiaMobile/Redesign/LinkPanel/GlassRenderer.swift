import Metal
import QuartzCore
import simd

struct GlassUniforms {
    var size: SIMD2<Float> = .zero
    var panelCentre: SIMD2<Float> = .zero
    var panelHalf: SIMD2<Float> = .zero
    var dropCentre: SIMD2<Float> = .zero
    var panelRadius: Float = 0
    var dropRadius: Float = 0
    var melt: Float = 0
    var dark: Float = 0
    var tint: SIMD4<Float> = .zero
    var edge: SIMD4<Float> = .zero
}

struct GlassBackdrop {
    let sharp: any MTLTexture
    let half: any MTLTexture
    let soft: any MTLTexture
}

@MainActor
final class GlassRenderer {
    static let shared = GlassRenderer()
    static let captureScale: CGFloat = 2

    private struct Pipelines: Sendable {
        let queue: any MTLCommandQueue
        let soften: any MTLRenderPipelineState
        let glass: any MTLRenderPipelineState
    }

    let device = MTLCreateSystemDefaultDevice()
    private var pipelines: Pipelines?
    private var preparation: Task<Pipelines?, Never>?

    var isReady: Bool { pipelines != nil }

    func prepare() async {
        guard pipelines == nil, let device else { return }
        let task = preparation ?? Task { await Self.build(on: device) }
        preparation = task
        pipelines = await task.value
    }

    @concurrent
    private nonisolated static func build(on device: any MTLDevice) async -> Pipelines? {
        guard let library = try? await device.makeLibrary(source: GlassShader.source, options: nil),
              let queue = device.makeCommandQueue() else { return nil }
        func pipeline(_ fragment: String) throws -> any MTLRenderPipelineState {
            let descriptor = MTLRenderPipelineDescriptor()
            descriptor.vertexFunction = library.makeFunction(name: "coverVertex")
            descriptor.fragmentFunction = library.makeFunction(name: fragment)
            descriptor.colorAttachments[0].pixelFormat = .bgra8Unorm
            return try device.makeRenderPipelineState(descriptor: descriptor)
        }
        guard let soften = try? pipeline("softenFragment"),
              let glass = try? pipeline("glassFragment") else { return nil }
        return Pipelines(queue: queue, soften: soften, glass: glass)
    }

    func makeBackdrop(width: Int, height: Int) -> GlassBackdrop? {
        func texture(_ width: Int, _ height: Int, mipmapped: Bool) -> (any MTLTexture)? {
            let descriptor = MTLTextureDescriptor.texture2DDescriptor(
                pixelFormat: .bgra8Unorm, width: max(width, 1), height: max(height, 1), mipmapped: mipmapped
            )
            descriptor.usage = [.shaderRead, .renderTarget]
            return device?.makeTexture(descriptor: descriptor)
        }
        guard let sharp = texture(width, height, mipmapped: true),
              let half = texture(width / 4, height / 4, mipmapped: false),
              let soft = texture(width / 4, height / 4, mipmapped: false) else { return nil }
        return GlassBackdrop(sharp: sharp, half: half, soft: soft)
    }

    func soften(_ backdrop: GlassBackdrop) {
        guard let pipelines, let buffer = pipelines.queue.makeCommandBuffer() else { return }
        if backdrop.sharp.mipmapLevelCount > 1, let blit = buffer.makeBlitCommandEncoder() {
            blit.generateMipmaps(for: backdrop.sharp)
            blit.endEncoding()
        }
        let across = SIMD4<Float>(1 / Float(backdrop.half.width), 0, 2, 0)
        let down = SIMD4<Float>(0, 1 / Float(backdrop.soft.height), 0, 0)
        for (source, target, stride) in [(backdrop.sharp, backdrop.half, across), (backdrop.half, backdrop.soft, down)] {
            guard let encoder = buffer.makeRenderCommandEncoder(descriptor: pass(to: target)) else { continue }
            var stride = stride
            encoder.setRenderPipelineState(pipelines.soften)
            encoder.setFragmentTexture(source, index: 0)
            encoder.setFragmentBytes(&stride, length: MemoryLayout<SIMD4<Float>>.stride, index: 0)
            encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
            encoder.endEncoding()
        }
        buffer.commit()
    }

    func draw(_ uniforms: GlassUniforms, over backdrop: GlassBackdrop, in layer: CAMetalLayer) {
        guard let pipelines, let drawable = layer.nextDrawable(),
              let buffer = pipelines.queue.makeCommandBuffer(),
              let encoder = buffer.makeRenderCommandEncoder(descriptor: pass(to: drawable.texture)) else { return }
        var uniforms = uniforms
        encoder.setRenderPipelineState(pipelines.glass)
        encoder.setFragmentBytes(&uniforms, length: MemoryLayout<GlassUniforms>.stride, index: 0)
        encoder.setFragmentTexture(backdrop.sharp, index: 0)
        encoder.setFragmentTexture(backdrop.soft, index: 1)
        encoder.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3)
        encoder.endEncoding()
        buffer.commit()
        buffer.waitUntilScheduled()
        drawable.present()
    }

    private func pass(to texture: any MTLTexture) -> MTLRenderPassDescriptor {
        let descriptor = MTLRenderPassDescriptor()
        descriptor.colorAttachments[0].texture = texture
        descriptor.colorAttachments[0].loadAction = .clear
        descriptor.colorAttachments[0].clearColor = MTLClearColor(red: 0, green: 0, blue: 0, alpha: 0)
        descriptor.colorAttachments[0].storeAction = .store
        return descriptor
    }
}
