//! GPU-accelerated rendering using wgpu
//!
//! Provides a wgpu-based renderer for presenting the game's 8-bit paletted
//! frame buffer to the screen with proper aspect ratio scaling.
//!
//! Threading model:
//! - Game thread: renders to 8-bit buffer, calls rust_submit_frame()
//! - Main thread: uploads to GPU, renders via wgpu in AboutToWait
//!
//! Communication: Double-buffered frame transfer with atomic dirty flag.
//!
//! Shutdown safety:
//! - SHUTTING_DOWN flag prevents frame submissions during exit
//! - This avoids crashes when std::process::exit destroys static objects

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use wgpu::util::DeviceExt;
use winit::window::Window;

/// Game resolution
pub const GAME_WIDTH: u32 = 640;
pub const GAME_HEIGHT: u32 = 400;
pub const GAME_ASPECT: f32 = GAME_WIDTH as f32 / GAME_HEIGHT as f32; // 1.6

/// Frame buffer for double-buffered transfer between game and render threads
struct FrameBuffer {
    /// Pixel data (8-bit indices)
    pixels: [u8; (GAME_WIDTH * GAME_HEIGHT) as usize],
    /// Palette data (256 * 3 = 768 bytes, RGB)
    palette: [u8; 768],
}

impl Default for FrameBuffer {
    fn default() -> Self {
        Self {
            pixels: [0u8; (GAME_WIDTH * GAME_HEIGHT) as usize],
            palette: [0u8; 768],
        }
    }
}

/// Double-buffered frame data for thread-safe transfer
struct DoubleBuffer {
    /// Two buffers for ping-pong
    buffers: [Mutex<FrameBuffer>; 2],
    /// Index of the buffer being written to (0 or 1)
    write_index: AtomicUsize,
    /// Flag indicating a new frame is ready for rendering
    dirty: AtomicBool,
}

impl Default for DoubleBuffer {
    fn default() -> Self {
        Self {
            buffers: [Mutex::new(FrameBuffer::default()), Mutex::new(FrameBuffer::default())],
            write_index: AtomicUsize::new(0),
            dirty: AtomicBool::new(false),
        }
    }
}

/// Global double buffer for frame transfer
static FRAME_BUFFER: OnceLock<DoubleBuffer> = OnceLock::new();

/// Shutdown flag - when true, rust_submit_frame becomes a no-op
/// This prevents crashes when std::process::exit destroys static objects
/// while the game thread is still trying to submit frames
static SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);

fn get_frame_buffer() -> &'static DoubleBuffer {
    FRAME_BUFFER.get_or_init(DoubleBuffer::default)
}

/// Signal that shutdown has started - frame submissions will be ignored
/// Called from event_loop.rs when graceful shutdown begins
pub fn signal_shutdown() {
    log::info!("SHUTDOWN: Graphics subsystem entering shutdown mode");
    SHUTTING_DOWN.store(true, Ordering::SeqCst);
}

/// Check if we're shutting down
fn is_shutting_down() -> bool {
    SHUTTING_DOWN.load(Ordering::SeqCst)
}

/// Submit a frame from the game thread (called from C++)
///
/// # Safety
/// - `pixels` must point to `width * height` bytes of pixel data
/// - `palette` must point to 768 bytes (256 * 3) of RGB palette data
#[no_mangle]
pub unsafe extern "C" fn rust_submit_frame(
    pixels: *const u8,
    palette: *const u8,
    width: i32,
    height: i32,
) {
    // CRITICAL: Check shutdown flag FIRST before accessing any static data
    // This prevents crashes when std::process::exit destroys FRAME_BUFFER
    // while we're in the middle of a memmove
    if is_shutting_down() {
        return;
    }

    if pixels.is_null() || palette.is_null() {
        return;
    }

    let width = width as u32;
    let height = height as u32;

    if width != GAME_WIDTH || height != GAME_HEIGHT {
        log::warn!("Frame size mismatch: {}x{} expected {}x{}", width, height, GAME_WIDTH, GAME_HEIGHT);
        return;
    }

    let buffer = get_frame_buffer();

    // Get write index and lock that buffer
    let write_idx = buffer.write_index.load(Ordering::Acquire);
    if let Ok(mut frame) = buffer.buffers[write_idx].lock() {
        // Copy pixel and palette data
        std::ptr::copy_nonoverlapping(
            pixels,
            frame.pixels.as_mut_ptr(),
            (GAME_WIDTH * GAME_HEIGHT) as usize,
        );
        std::ptr::copy_nonoverlapping(
            palette,
            frame.palette.as_mut_ptr(),
            768,
        );
    }

    // Swap write index and mark dirty
    let next_idx = 1 - write_idx;
    buffer.write_index.store(next_idx, Ordering::Release);
    buffer.dirty.store(true, Ordering::Release);
}

/// Check if a new frame is ready for rendering (called from main thread)
pub fn check_frame_ready() -> bool {
    let buffer = get_frame_buffer();
    buffer.dirty.load(Ordering::Acquire)
}

/// Clear the dirty flag after rendering
fn clear_frame_dirty() {
    let buffer = get_frame_buffer();
    buffer.dirty.store(false, Ordering::Release);
}

/// Get the current read buffer index (opposite of write index)
fn get_read_index() -> usize {
    let buffer = get_frame_buffer();
    let write_idx = buffer.write_index.load(Ordering::Acquire);
    1 - write_idx
}

/// Uniforms for aspect ratio correction
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct ViewportUniforms {
    /// Scale factor for X (1.0 if letterboxed, <1.0 if pillarboxed)
    scale_x: f32,
    /// Scale factor for Y (1.0 if pillarboxed, <1.0 if letterboxed)
    scale_y: f32,
    /// Offset for X (0.0 if letterboxed, >0.0 if pillarboxed)
    offset_x: f32,
    /// Offset for Y (0.0 if pillarboxed, >0.0 if letterboxed)
    offset_y: f32,
}

impl ViewportUniforms {
    fn calculate(window_width: u32, window_height: u32) -> Self {
        let win_aspect = window_width as f32 / window_height.max(1) as f32;

        if win_aspect > GAME_ASPECT {
            // Pillarbox (black bars on sides)
            let scale_x = GAME_ASPECT / win_aspect;
            let offset_x = (1.0 - scale_x) / 2.0;
            Self {
                scale_x,
                scale_y: 1.0,
                offset_x,
                offset_y: 0.0,
            }
        } else {
            // Letterbox (black bars top/bottom)
            let scale_y = win_aspect / GAME_ASPECT;
            let offset_y = (1.0 - scale_y) / 2.0;
            Self {
                scale_x: 1.0,
                scale_y,
                offset_x: 0.0,
                offset_y,
            }
        }
    }
}

/// GPU renderer using wgpu
pub struct GpuRenderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    render_pipeline: wgpu::RenderPipeline,
    /// Texture for the 8-bit paletted frame buffer (R8Uint)
    paletted_texture: wgpu::Texture,
    /// Texture for the 256-color palette (256x1 RGBA)
    palette_texture: wgpu::Texture,
    /// Bind group for textures and uniforms
    bind_group: wgpu::BindGroup,
    /// Uniform buffer for viewport scaling
    uniform_buffer: wgpu::Buffer,
    /// Bind group layout (needed for recreation)
    bind_group_layout: wgpu::BindGroupLayout,
    /// Sampler for textures
    sampler: wgpu::Sampler,
    /// Current window size
    window_size: (u32, u32),
}

impl GpuRenderer {
    /// Create a new GPU renderer for the given window
    pub async fn new(window: Arc<Window>) -> Result<Self, String> {
        let size = window.inner_size();

        // Create wgpu instance
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            dx12_shader_compiler: Default::default(),
            flags: wgpu::InstanceFlags::default(),
            gles_minor_version: wgpu::Gles3MinorVersion::default(),
        });

        // Create surface from window
        let surface = instance
            .create_surface(window)
            .map_err(|e| format!("Failed to create surface: {}", e))?;

        // Request adapter
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .ok_or("Failed to find suitable GPU adapter")?;

        log::info!("Using GPU: {}", adapter.get_info().name);

        // Request device
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::default(),
                    label: Some("Game Device"),
                },
                None,
            )
            .await
            .map_err(|e| format!("Failed to create device: {}", e))?;

        // Configure surface
        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        // Create shader module
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Fullscreen Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/fullscreen.wgsl").into()),
        });

        // Create paletted texture (R8Uint, 640x400)
        let paletted_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Paletted Texture"),
            size: wgpu::Extent3d {
                width: GAME_WIDTH,
                height: GAME_HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        // Create palette texture (RGBA8, 256x1)
        let palette_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Palette Texture"),
            size: wgpu::Extent3d {
                width: 256,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        // Create sampler (nearest neighbor for pixel-perfect scaling)
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Pixel Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        // Create uniform buffer
        let uniforms = ViewportUniforms::calculate(size.width, size.height);
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Viewport Uniforms"),
            contents: bytemuck::cast_slice(&[uniforms]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // Create bind group layout
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Texture Bind Group Layout"),
            entries: &[
                // Paletted texture
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // Palette texture
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // Sampler
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // Uniforms
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        // Create bind group
        let paletted_view = paletted_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let palette_view = palette_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Texture Bind Group"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&paletted_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&palette_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: uniform_buffer.as_entire_binding(),
                },
            ],
        });

        // Create pipeline layout
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Render Pipeline Layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        // Create render pipeline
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
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
        });

        Ok(Self {
            surface,
            device,
            queue,
            config,
            render_pipeline,
            paletted_texture,
            palette_texture,
            bind_group,
            uniform_buffer,
            bind_group_layout,
            sampler,
            window_size: (size.width, size.height),
        })
    }

    /// Handle window resize
    pub fn resize(&mut self, new_size: winit::dpi::PhysicalSize<u32>) {
        if new_size.width > 0 && new_size.height > 0 {
            self.config.width = new_size.width;
            self.config.height = new_size.height;
            self.surface.configure(&self.device, &self.config);
            self.window_size = (new_size.width, new_size.height);

            // Update viewport uniforms
            let uniforms = ViewportUniforms::calculate(new_size.width, new_size.height);
            self.queue.write_buffer(&self.uniform_buffer, 0, bytemuck::cast_slice(&[uniforms]));

            log::info!("Resized to {}x{}", new_size.width, new_size.height);
        }
    }

    /// Render a frame
    pub fn render(&mut self) {
        // Get the latest frame data
        let buffer = get_frame_buffer();
        let read_idx = get_read_index();

        if let Ok(frame) = buffer.buffers[read_idx].lock() {
            // Upload paletted pixels
            self.queue.write_texture(
                wgpu::ImageCopyTexture {
                    texture: &self.paletted_texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &frame.pixels,
                wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(GAME_WIDTH),
                    rows_per_image: Some(GAME_HEIGHT),
                },
                wgpu::Extent3d {
                    width: GAME_WIDTH,
                    height: GAME_HEIGHT,
                    depth_or_array_layers: 1,
                },
            );

            // Convert 6-bit RGB palette to 8-bit RGBA and upload
            let mut palette_rgba = [0u8; 256 * 4];
            for i in 0..256 {
                // Convert 6-bit to 8-bit: shift left 2, then OR with upper bits for full range
                let r = frame.palette[i * 3];
                let g = frame.palette[i * 3 + 1];
                let b = frame.palette[i * 3 + 2];
                palette_rgba[i * 4] = r << 2 | r >> 4;
                palette_rgba[i * 4 + 1] = g << 2 | g >> 4;
                palette_rgba[i * 4 + 2] = b << 2 | b >> 4;
                palette_rgba[i * 4 + 3] = 255;
            }

            self.queue.write_texture(
                wgpu::ImageCopyTexture {
                    texture: &self.palette_texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &palette_rgba,
                wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(256 * 4),
                    rows_per_image: Some(1),
                },
                wgpu::Extent3d {
                    width: 256,
                    height: 1,
                    depth_or_array_layers: 1,
                },
            );
        }

        // Clear dirty flag
        clear_frame_dirty();

        // Get surface texture
        let output = match self.surface.get_current_texture() {
            Ok(output) => output,
            Err(wgpu::SurfaceError::Lost) => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            Err(wgpu::SurfaceError::OutOfMemory) => {
                log::error!("Out of memory");
                return;
            }
            Err(e) => {
                log::error!("Surface error: {:?}", e);
                return;
            }
        };

        let view = output.texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Create command encoder
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Render Encoder"),
        });

        // Render pass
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
                occlusion_query_set: None,
                timestamp_writes: None,
            });

            render_pass.set_pipeline(&self.render_pipeline);
            render_pass.set_bind_group(0, &self.bind_group, &[]);
            render_pass.draw(0..3, 0..1); // Fullscreen triangle
        }

        // Submit
        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();
    }
}
