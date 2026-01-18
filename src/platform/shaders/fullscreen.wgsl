// Fullscreen triangle shader for rendering 8-bit paletted frame buffer
//
// Renders a fullscreen triangle and performs palette lookup to convert
// 8-bit indices to RGBA colors. Supports aspect-ratio-correct scaling
// with letterboxing/pillarboxing.

// Viewport uniforms for aspect ratio correction
struct ViewportUniforms {
    scale_x: f32,
    scale_y: f32,
    offset_x: f32,
    offset_y: f32,
}

@group(0) @binding(0)
var paletted_texture: texture_2d<u32>;

@group(0) @binding(1)
var palette_texture: texture_2d<f32>;

@group(0) @binding(2)
var tex_sampler: sampler;

@group(0) @binding(3)
var<uniform> viewport: ViewportUniforms;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

// Fullscreen triangle - no vertex buffer needed
// Vertices: (-1, -1), (3, -1), (-1, 3)
// Covers the entire clip space with a single triangle
@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var output: VertexOutput;

    // Generate fullscreen triangle coordinates
    let x = f32(i32(vertex_index & 1u) * 4 - 1);
    let y = f32(i32(vertex_index >> 1u) * 4 - 1);

    output.position = vec4<f32>(x, y, 0.0, 1.0);

    // Calculate UV coordinates (0,0 top-left to 1,1 bottom-right)
    // Note: Flip Y because texture origin is top-left
    output.uv = vec2<f32>((x + 1.0) * 0.5, (1.0 - y) * 0.5);

    return output;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    // Apply aspect ratio correction
    // Transform UV from screen space to game space
    let game_u = (input.uv.x - viewport.offset_x) / viewport.scale_x;
    let game_v = (input.uv.y - viewport.offset_y) / viewport.scale_y;

    // Check if we're in the letterbox/pillarbox area (black bars)
    if (game_u < 0.0 || game_u > 1.0 || game_v < 0.0 || game_v > 1.0) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0); // Black
    }

    // Get texture dimensions
    let tex_size = textureDimensions(paletted_texture);

    // Calculate texel coordinates (integer for pixel-perfect sampling)
    let texel_x = u32(game_u * f32(tex_size.x));
    let texel_y = u32(game_v * f32(tex_size.y));

    // Clamp to texture bounds
    let clamped_x = min(texel_x, tex_size.x - 1u);
    let clamped_y = min(texel_y, tex_size.y - 1u);

    // Sample the paletted texture (R8Uint) - returns u32 in range [0, 255]
    let palette_index = textureLoad(paletted_texture, vec2<u32>(clamped_x, clamped_y), 0).r;

    // Sample the palette texture (256x1 RGBA) at the palette index
    // Use textureLoad for exact texel sampling
    let color = textureLoad(palette_texture, vec2<u32>(palette_index, 0u), 0);

    return color;
}
