struct Light {
    // Physical width, height, band width, envelope level.
    geometry: vec4f,
    start: vec4f,
    end: vec4f,
}

@group(0) @binding(0) var<uniform> light: Light;

// Four trapezoids meet along the diagonals. Leave the interior unrasterized.
@vertex
fn vertex(@builtin(vertex_index) vertex_id: u32, @builtin(instance_index) side: u32)
    -> @builtin(position) vec4f {
    let corners = array(vec2f(0, 0), vec2f(1, 0), vec2f(1, 1), vec2f(0, 1));
    let index = array(0u, 1u, 2u, 2u, 1u, 3u)[vertex_id];
    let corner = corners[(side + index % 2u) % 4u];
    let size = light.geometry.xy;
    let inset = f32(index / 2u) * light.geometry.z;
    let pixel = mix(vec2f(inset), size - vec2f(inset), corner);
    return vec4f(pixel / size * vec2f(2, -2) + vec2f(-1, 1), 0, 1);
}

@fragment
fn fragment(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let size = light.geometry.xy;
    let edge = min(position.xy, size - position.xy);
    let distance = max(0.0, min(edge.x, edge.y) - 0.5);
    let along = dot(position.xy / size, vec2f(0.65, 0.35));
    let color = mix(light.start.rgb, light.end.rgb, smoothstep(0.05, 0.95, along));
    let halo = max(0.0, 1.0 - distance / light.geometry.z);
    let rim = 1.0 - smoothstep(0.0, 1.5, distance);
    let alpha = light.geometry.w * (0.46 * halo * halo + 0.54 * rim);
    var rgb = color * alpha;
    // DirectComposition needs premultiplied display values. Compensate for
    // the hardware encoder if the swap chain only offers an sRGB view.
    if light.start.w > 0.0 {
        rgb = select(rgb / 12.92, pow((rgb + 0.055) / 1.055, vec3f(2.4)), rgb > vec3f(0.04045));
    }
    return vec4f(rgb, alpha);
}
