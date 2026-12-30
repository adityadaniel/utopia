enum GlassShader {
    static let source = """
    #include <metal_stdlib>
    using namespace metal;

    struct Glass {
        float2 size;
        float2 panelCentre;
        float2 panelHalf;
        float2 dropCentre;
        float panelRadius;
        float dropRadius;
        float melt;
        float dark;
        float4 tint;
        float4 edge;
    };

    struct Varying {
        float4 position [[position]];
        float2 uv;
    };

    vertex Varying coverVertex(uint id [[vertex_id]]) {
        float2 corner = float2((id << 1) & 2, id & 2);
        Varying out;
        out.position = float4(corner * float2(2, -2) + float2(-1, 1), 0, 1);
        out.uv = corner;
        return out;
    }

    fragment float4 softenFragment(Varying in [[stage_in]],
                                   texture2d<float> picture [[texture(0)]],
                                   constant float4 &stride [[buffer(0)]]) {
        constexpr sampler smooth(filter::linear, mip_filter::linear, address::clamp_to_edge);
        float4 sum = 0;
        float total = 0;
        for (int step = -10; step <= 10; step++) {
            float weight = exp(-float(step * step) / 36.0);
            sum += picture.sample(smooth, in.uv + stride.xy * float(step), level(stride.z)) * weight;
            total += weight;
        }
        return sum / total;
    }

    static float boxDistance(float2 p, float2 halfSize, float radius) {
        float r = min(radius, min(halfSize.x, halfSize.y));
        float2 q = abs(p) - halfSize + r;
        return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
    }

    static float outline(float2 p, constant Glass &glass) {
        float panel = boxDistance(p - glass.panelCentre, glass.panelHalf, glass.panelRadius);
        if (glass.melt < 0.5) return panel;
        float drop = length(p - glass.dropCentre) - glass.dropRadius;
        float near = max(glass.melt - abs(panel - drop), 0.0) / glass.melt;
        return min(panel, drop) - near * near * glass.melt * 0.25;
    }

    fragment float4 glassFragment(Varying in [[stage_in]],
                                  constant Glass &glass [[buffer(0)]],
                                  texture2d<float> sharp [[texture(0)]],
                                  texture2d<float> soft [[texture(1)]]) {
        constexpr sampler smooth(filter::linear, address::clamp_to_edge);
        float2 p = in.uv * glass.size;
        float d = outline(p, glass);
        float pixel = max(fwidth(p.x), 0.001);
        float inside = saturate(0.5 - d / pixel);

        float2 slope = float2(outline(p + float2(0.5, 0), glass) - outline(p - float2(0.5, 0), glass),
                              outline(p + float2(0, 0.5), glass) - outline(p - float2(0, 0.5), glass));
        float2 normal = slope / max(length(slope), 0.001);

        float below = max(outline(p - float2(0, 3), glass), 0.0);
        float shade = exp(-below * below / 90.0) * mix(0.09, 0.30, glass.dark);
        shade += exp(-max(d, 0.0) / 1.0) * mix(0.10, 0.35, glass.dark);
        shade = min(shade, 0.6) * (1.0 - inside);

        float bend = 1.0 - saturate(-d / 20.0);
        float lift = 1.0 - sqrt(max(1.0 - bend * bend, 0.0));
        float2 shift = normal * lift * 30.0;
        float2 red = (p - shift * 1.06) / glass.size;
        float2 green = (p - shift) / glass.size;
        float2 blue = (p - shift * 0.94) / glass.size;
        float3 blurred = float3(soft.sample(smooth, red).r, soft.sample(smooth, green).g, soft.sample(smooth, blue).b);
        float3 clear = float3(sharp.sample(smooth, red).r, sharp.sample(smooth, green).g, sharp.sample(smooth, blue).b);
        float3 seen = mix(blurred, clear, 0.55 * lift);
        float grey = dot(seen, float3(0.2126, 0.7152, 0.0722));
        seen = clamp(mix(float3(grey), seen, 1.5), 0.0, 1.0);
        float3 body = mix(seen, glass.tint.rgb, glass.tint.a * (1.0 - 0.35 * lift));

        float facing = dot(normal, normalize(float2(-0.45, -0.9)));
        float light = 0.35 + 0.65 * facing * facing;
        float line = exp(-pow((d + 1.1) / 0.7, 2.0));
        float glow = exp(d / 5.0) * 0.10;
        body += (line * mix(0.75, 0.34, glass.dark) + glow) * light * (1.0 - glass.edge.a);
        body -= (1.0 - glass.dark) * 0.10 * exp(-pow((d + 0.3) / 0.6, 2.0));
        body = mix(body, glass.edge.rgb, glass.edge.a * saturate(1.5 - abs(d + 0.75) / 0.75));

        float grain = fract(sin(dot(in.position.xy, float2(12.9898, 78.233))) * 43758.5453) - 0.5;
        body = saturate(body + grain / 255.0);
        return float4(body * inside, inside + shade);
    }
    """
}
