# Phase 1.5: Rust Graphics (wgpu / Metal)

## Goal
Replace SDL2 rendering with Rust's `wgpu`, which provides a Metal backend on macOS. The game will render to an 8-bit paletted buffer (as before), and Rust will upload that to a GPU texture for display.

## Prerequisites
- Phase 1.4 complete (Rust event loop working)
- Game fully playable with Rust window and input

## Deliverables
- [ ] wgpu initialized with Metal backend on macOS
- [ ] Game renders to 8-bit buffer in C++
- [ ] Rust uploads buffer to GPU texture
- [ ] Palette conversion in shader (optional) or CPU
- [ ] VSync and frame presentation
- [ ] Game fully playable

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│  C++ Game Rendering                                         │
│  ┌───────────────────────────────────────────────────────┐ │
│  │  8-bit Paletted Frame Buffer (640x400)                │ │
│  │  - Game draws sprites, UI, etc.                       │ │
│  │  - Uses palette indices (0-255)                       │ │
│  └───────────────────────────────────────────────────────┘ │
│                          │                                  │
│                          ▼ FFI (pointer to buffer)          │
└──────────────────────────┼──────────────────────────────────┘
                           │
┌──────────────────────────┼──────────────────────────────────┐
│  Rust Graphics Layer     │                                  │
│                          ▼                                  │
│  ┌───────────────────────────────────────────────────────┐ │
│  │  Palette Conversion (CPU or GPU)                      │ │
│  │  - 8-bit indices → 32-bit RGBA                        │ │
│  │  - Uses current game palette                          │ │
│  └───────────────────────────────────────────────────────┘ │
│                          │                                  │
│                          ▼                                  │
│  ┌───────────────────────────────────────────────────────┐ │
│  │  wgpu Texture Upload                                  │ │
│  │  - Copy RGBA data to GPU texture                      │ │
│  │  - Single fullscreen quad                             │ │
│  └───────────────────────────────────────────────────────┘ │
│                          │                                  │
│                          ▼                                  │
│  ┌───────────────────────────────────────────────────────┐ │
│  │  Metal Rendering (via wgpu)                           │ │
│  │  - Present to window surface                          │ │
│  │  - VSync                                              │ │
│  └───────────────────────────────────────────────────────┘ │
└─────────────────────────────────────────────────────────────┘
```

## Key Insight

The game renders everything to an 8-bit paletted buffer. We don't need to port any rendering code - we just need to:
1. Let C++ render to the buffer (unchanged)
2. Convert palette → RGBA
3. Upload to GPU texture
4. Draw fullscreen quad

This is essentially what SDL2 already does - we're just doing it ourselves.

## Implementation Steps

### Step 1: Add Dependencies

**Cargo.toml**
```toml
[dependencies]
wgpu = "0.18"
pollster = "0.3"  # For blocking on async
bytemuck = { version = "1.14", features = ["derive"] }
```

### Step 2: Create Graphics Module

**src/platform/graphics.rs**
```rust
//! Graphics rendering with wgpu

use std::sync::Arc;
use wgpu::util::DeviceExt;
use winit::window::Window;

/// Frame buffer dimensions
pub const FRAME_WIDTH: u32 = 640;
pub const FRAME_HEIGHT: u32 = 400;

/// Graphics context
pub struct Graphics {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    render_pipeline: wgpu::RenderPipeline,
    texture: wgpu::Texture,
    texture_bind_group: wgpu::BindGroup,

    // Staging buffer for frame data
    staging_buffer: Vec<u8>,

    // Current palette (256 colors, RGB)
    palette: [[u8; 3]; 256],
}

impl Graphics {
    pub fn new(window: Arc<Window>) -> Self {
        let size = window.inner_size();

        // Create wgpu instance
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::METAL, // Use Metal on macOS
            ..Default::default()
        });

        // Create surface
        let surface = instance.create_surface(window.clone()).unwrap();

        // Get adapter
        let adapter = pollster::block_on(instance.request_adapter(
            &wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            },
        )).unwrap();

        // Create device and queue
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("Game Device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
            },
            None,
        )).unwrap();

        // Configure surface
        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps.formats.iter()
            .find(|f| f.is_srgb())
            .copied()
            .unwrap_or(surface_caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.width,
            height: size.height,
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        // Create texture for frame buffer
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Frame Texture"),
            size: wgpu::Extent3d {
                width: FRAME_WIDTH,
                height: FRAME_HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        let texture_view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest, // Pixel-perfect scaling
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        // Create bind group layout and bind group
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Texture Bind Group Layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let texture_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Texture Bind Group"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        // Create shader
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Fullscreen Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/fullscreen.wgsl").into()),
        });

        // Create render pipeline
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Pipeline Layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let render_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Render Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs_main",
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs_main",
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
        });

        Self {
            surface,
            device,
            queue,
            config,
            render_pipeline,
            texture,
            texture_bind_group,
            staging_buffer: vec![0u8; (FRAME_WIDTH * FRAME_HEIGHT * 4) as usize],
            palette: [[0u8; 3]; 256],
        }
    }

    /// Update the palette
    pub fn set_palette(&mut self, palette: &[[u8; 3]; 256]) {
        self.palette = *palette;
    }

    /// Upload paletted frame buffer and render
    pub fn present_frame(&mut self, paletted_buffer: &[u8]) {
        // Convert paletted → RGBA
        for (i, &index) in paletted_buffer.iter().enumerate() {
            let rgb = self.palette[index as usize];
            let offset = i * 4;
            self.staging_buffer[offset] = rgb[0];     // R
            self.staging_buffer[offset + 1] = rgb[1]; // G
            self.staging_buffer[offset + 2] = rgb[2]; // B
            self.staging_buffer[offset + 3] = 255;    // A
        }

        // Upload to GPU texture
        self.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &self.staging_buffer,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(FRAME_WIDTH * 4),
                rows_per_image: Some(FRAME_HEIGHT),
            },
            wgpu::Extent3d {
                width: FRAME_WIDTH,
                height: FRAME_HEIGHT,
                depth_or_array_layers: 1,
            },
        );

        // Render
        let output = self.surface.get_current_texture().unwrap();
        let view = output.texture.create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Render Encoder"),
        });

        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });

            render_pass.set_pipeline(&self.render_pipeline);
            render_pass.set_bind_group(0, &self.texture_bind_group, &[]);
            render_pass.draw(0..6, 0..1); // Fullscreen quad (2 triangles)
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();
    }

    /// Handle window resize
    pub fn resize(&mut self, new_size: (u32, u32)) {
        if new_size.0 > 0 && new_size.1 > 0 {
            self.config.width = new_size.0;
            self.config.height = new_size.1;
            self.surface.configure(&self.device, &self.config);
        }
    }
}
```

### Step 3: Create Fullscreen Shader

**src/platform/shaders/fullscreen.wgsl**
```wgsl
// Vertex shader - generates fullscreen quad
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) tex_coords: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    // Generate fullscreen triangle pair
    var positions = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
    );

    var tex_coords = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0),
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(1.0, 0.0),
    );

    var output: VertexOutput;
    output.position = vec4<f32>(positions[vertex_index], 0.0, 1.0);
    output.tex_coords = tex_coords[vertex_index];
    return output;
}

// Fragment shader - sample texture
@group(0) @binding(0)
var t_diffuse: texture_2d<f32>;
@group(0) @binding(1)
var s_diffuse: sampler;

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return textureSample(t_diffuse, s_diffuse, in.tex_coords);
}
```

### Step 4: FFI for Frame Presentation

**src/ffi/graphics.rs**
```rust
//! Graphics FFI

use crate::platform::graphics::Graphics;
use std::os::raw::c_uchar;

// Global graphics instance
static mut GRAPHICS: Option<Graphics> = None;

/// Initialize graphics (called after window is created)
#[no_mangle]
pub unsafe extern "C" fn rust_graphics_init() {
    // Graphics is initialized when window is created
}

/// Set the palette (called when game changes palette)
#[no_mangle]
pub unsafe extern "C" fn rust_set_palette(palette: *const [c_uchar; 3]) {
    if let Some(gfx) = GRAPHICS.as_mut() {
        let palette_slice = std::slice::from_raw_parts(palette, 256);
        let mut palette_array = [[0u8; 3]; 256];
        for (i, rgb) in palette_slice.iter().enumerate() {
            // Game uses 6-bit RGB (0-63), convert to 8-bit (0-255)
            palette_array[i][0] = (rgb[0] << 2) | (rgb[0] >> 4);
            palette_array[i][1] = (rgb[1] << 2) | (rgb[1] >> 4);
            palette_array[i][2] = (rgb[2] << 2) | (rgb[2] >> 4);
        }
        gfx.set_palette(&palette_array);
    }
}

/// Present a frame (called when game finishes rendering)
#[no_mangle]
pub unsafe extern "C" fn rust_present_frame(buffer: *const c_uchar, width: i32, height: i32) {
    if let Some(gfx) = GRAPHICS.as_mut() {
        let size = (width * height) as usize;
        let buffer_slice = std::slice::from_raw_parts(buffer, size);
        gfx.present_frame(buffer_slice);
    }
}
```

### Step 5: Modify C++ to Use Rust Graphics

**SDLLIB/drawbuff_sdl.cpp** - Replace `Update_Window_Surface`:
```cpp
#ifdef USE_RUST_GRAPHICS
extern "C" {
    void rust_set_palette(unsigned char (*palette)[3]);
    void rust_present_frame(unsigned char* buffer, int width, int height);
}
#endif

void GraphicBufferClass::Update_Window_Surface()
{
#ifdef USE_RUST_GRAPHICS
    // Let Rust handle the presentation
    rust_present_frame(this->Buffer, this->Width, this->Height);
#else
    // Original SDL code...
#endif
}

bool Set_Palette(void *palette)
{
#ifdef USE_RUST_GRAPHICS
    rust_set_palette((unsigned char(*)[3])palette);
#else
    // Original SDL code...
#endif
    return true;
}
```

## Testing Checklist

- [ ] `cargo build --bin ra` compiles
- [ ] Game renders correctly
- [ ] Colors are correct (palette conversion works)
- [ ] Frame rate is smooth (VSync working)
- [ ] Window resize works
- [ ] No visual artifacts or tearing
- [ ] Performance is equal or better than SDL

## Performance Considerations

- Palette conversion on CPU is fast enough (~1ms for 640x400)
- Could move to GPU shader for even better performance
- VSync prevents tearing
- Double buffering handled by wgpu

## Next Phase

Once graphics work correctly, proceed to [Phase 1.6: Rust Audio](PHASE1.6-RUST-AUDIO.md)

## Rollback

```bash
# Remove USE_RUST_GRAPHICS flag
# Revert drawbuff_sdl.cpp
# SDL rendering still works as fallback
```
