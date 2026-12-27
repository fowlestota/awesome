@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var image_sampler: sampler;

struct VertexIn {
    // Already in clip space.
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) shape: u32,
}

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) shape: u32,
}

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    return VertexOut(vec4(in.position, 0.0, 1.0), in.uv, in.color, in.shape);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    var color = textureSample(image, image_sampler, in.uv) * in.color;

    // Distance from the quad's center, 1.0 at the inscribed ellipse.
    let distance = length(in.uv * 2.0 - 1.0);
    // About one screen pixel, for an antialiased edge at any zoom.
    let edge = fwidth(distance);
    if in.shape == 1u {
        color.a *= 1.0 - smoothstep(1.0 - edge, 1.0, distance);
    }
    return color;
}
