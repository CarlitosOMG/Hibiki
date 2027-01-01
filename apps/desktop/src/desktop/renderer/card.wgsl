@group(0) @binding(0) var card: texture_2d<f32>;

struct Vertex {
    @builtin(position) position: vec4f,
    @location(0) pixel: vec2f,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Vertex {
    let p = array(vec2f(0, 0), vec2f(2, 0), vec2f(0, 2))[index];
    return Vertex(vec4f(p * vec2f(2, -2) + vec2f(-1, 1), 0, 1),
        p * vec2f(textureDimensions(card)));
}

@fragment
fn fragment(v: Vertex) -> @location(0) vec4f {
    let half_size = vec2f(textureDimensions(card)) * 0.5;
    let radius = half_size.y * 0.43;
    let offset = abs(v.pixel - half_size) - half_size + radius;
    let distance = length(max(offset, vec2f(0))) - radius;
    let alpha = 1.0 - smoothstep(-1.0, 0.0, distance);
    // GDI writes BGRX. Supply our own premultiplied coverage for the corners.
    let color = textureLoad(card, vec2i(v.pixel), 0).rgb;
    return vec4f(color * alpha, alpha);
}
