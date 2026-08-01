//! 2D rendering - sprites, shapes, text
//! Phase 8: GUI Framework

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::{
    Adapter, BindGroup, BindGroupLayout, BlendState, Buffer, BufferAddress,
    BufferSlice, Color, CommandEncoder, CompareFunction, Device, DeviceQueuePair,
    Face, FragmentState, ImageCopyBuffer, IndexFormat, Instance, LoadOp, Operations,
    PipelineLayout, PipelineLayoutDescriptor, PresentMode, Queue, RenderBundle,
    RenderBundleDescriptor, RenderPassColorAttachment, RenderPassDepthStencilAttachment,
    RenderPipeline, RenderPipelineDescriptor, RequestAdapterOptions, Sampler,
    SamplerBindingType, SamplerDescriptor, ShaderModule, ShaderSource, ShaderStages,
    Surface, SurfaceConfiguration, Texture, TextureDimension, TextureFormat,
    TextureSampleType, TextureUsages, TextureView, TextureViewDescriptor,
    TextureViewDimension, VertexAttribute, VertexBufferLayout, VertexFormat,
    VertexState, VertexStepMode,
};

use glam::{Mat4, Vec2, Vec3, Vec4};

/// RGBA Color
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Color { r, g, b, a }
    }

    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Color { r, g, b, a: 1.0 }
    }

    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Color { r, g, b, a }
    }

    pub const WHITE: Self = Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
    pub const BLACK: Self = Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const RED: Self = Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const GREEN: Self = Color { r: 0.0, g: 1.0, b: 0.0, a: 1.0 };
    pub const BLUE: Self = Color { r: 0.0, g: 0.0, b: 1.0, a: 1.0 };
    pub const YELLOW: Self = Color { r: 1.0, g: 1.0, b: 0.0, a: 1.0 };
    pub const CYAN: Self = Color { r: 0.0, g: 1.0, b: 1.0, a: 1.0 };
    pub const MAGENTA: Self = Color { r: 1.0, g: 0.0, b: 1.0, a: 1.0 };
    pub const TRANSPARENT: Self = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
    pub const GRAY: Self = Color { r: 0.5, g: 0.5, b: 0.5, a: 1.0 };

    pub fn to_wgpu_color(&self) -> wgpu::Color {
        wgpu::Color {
            r: self.r as f64,
            g: self.g as f64,
            b: self.b as f64,
            a: self.a as f64,
        }
    }

    pub fn to_vec4(&self) -> Vec4 {
        Vec4::new(self.r, self.g, self.b, self.a)
    }

    pub fn lerp(self, other: Color, t: f32) -> Color {
        Color {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
            a: self.a + (other.a - self.a) * t,
        }
    }
}

impl From<[f32; 4]> for Color {
    fn from(arr: [f32; 4]) -> Self {
        Color::rgba(arr[0], arr[1], arr[2], arr[3])
    }
}

impl From<[f32; 3]> for Color {
    fn from(arr: [f32; 3]) -> Self {
        Color::rgb(arr[0], arr[1], arr[2])
    }
}

/// 2D Rectangle
#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Rect { x, y, width, height }
    }

    pub fn from_size(width: f32, height: f32) -> Self {
        Rect { x: 0.0, y: 0.0, width, height }
    }

    pub fn from_points(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Rect {
            x: x1.min(x2),
            y: y1.min(y2),
            width: (x2 - x1).abs(),
            height: (y2 - y1).abs(),
        }
    }

    pub fn left(&self) -> f32 {
        self.x
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn top(&self) -> f32 {
        self.y
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub fn center(&self) -> Vec2 {
        Vec2::new(self.x + self.width * 0.5, self.y + self.height * 0.5)
    }

    pub fn contains_point(&self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.right() && y >= self.y && y <= self.bottom()
    }

    pub fn intersects(&self, other: &Rect) -> bool {
        self.x < other.x + other.width
            && self.x + self.width > other.x
            && self.y < other.y + other.height
            && self.y + self.height > other.y
    }

    pub fn union(&self, other: &Rect) -> Rect {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        let right = self.right().max(other.right());
        let bottom = self.bottom().max(other.bottom());
        Rect::from_points(x, y, right, bottom)
    }
}

/// Integer rectangle for texture coordinates
#[derive(Debug, Clone, Copy)]
pub struct IRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl IRect {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        IRect { x, y, width, height }
    }

    pub fn empty() -> Self {
        IRect::new(0, 0, 0, 0)
    }

    pub fn from_size(width: i32, height: i32) -> Self {
        IRect::new(0, 0, width, height)
    }
}

/// 2D Transform
#[derive(Debug, Clone, Copy)]
pub struct Transform2D {
    pub position: Vec2,
    pub rotation: f32,
    pub scale: Vec2,
    pub origin: Vec2,
}

impl Default for Transform2D {
    fn default() -> Self {
        Transform2D {
            position: Vec2::ZERO,
            rotation: 0.0,
            scale: Vec2::ONE,
            origin: Vec2::ZERO,
        }
    }
}

impl Transform2D {
    pub fn new(position: Vec2) -> Self {
        Transform2D {
            position,
            ..Default::default()
        }
    }

    pub fn with_rotation(mut self, rotation: f32) -> Self {
        self.rotation = rotation;
        self
    }

    pub fn with_scale(mut self, scale: Vec2) -> Self {
        self.scale = scale;
        self
    }

    pub fn matrix(&self) -> Mat4 {
        Mat4::from_translation(Vec3::new(self.position.x, self.position.y, 0.0))
            * Mat4::fromRotationZ(self.rotation)
            * Mat4::from_scale(Vec3::new(self.scale.x, self.scale.y, 1.0))
    }
}

/// Blend mode for rendering
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendMode {
    Alpha,
    Additive,
    Multiply,
    Screen,
    Overwrite,
}

impl BlendMode {
    pub fn to_blend_state(&self) -> Option<BlendState> {
        match self {
            BlendMode::Alpha => Some(BlendState::ALPHA_BLENDING),
            BlendMode::Additive => Some(BlendState::ADDITIVE),
            BlendMode::Screen => Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            BlendMode::Multiply | BlendMode::Overwrite => None,
        }
    }
}

/// Texture handle
#[derive(Debug, Clone)]
pub struct Texture {
    pub handle: Arc<Texture>,
    pub view: Arc<TextureView>,
    pub width: u32,
    pub height: u32,
    pub format: TextureFormat,
}

impl Texture {
    /// Create texture from image file
    pub async fn from_file(device: &Device, queue: &Queue, path: &Path) -> Result<Self, String> {
        let img = image::open(path).map_err(|e| e.to_string())?;
        let rgba = img.to_rgba8();
        let (width, height) = rgba.dimensions();

        Self::from_rgba(device, queue, &rgba.into_raw(), width, height)
    }

    /// Create texture from RGBA bytes
    pub fn from_rgba(device: &Device, queue: &Queue, data: &[u8], width: u32, height: u32) -> Result<Self, String> {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        Ok(Texture {
            handle: Arc::new(texture),
            view: Arc::new(view),
            width,
            height,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
        })
    }

    /// Create empty texture
    pub fn empty(device: &Device) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("empty_texture"),
            size: wgpu::Extent3d {
                width: 1,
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

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        Texture {
            handle: Arc::new(texture),
            view: Arc::new(view),
            width: 1,
            height: 1,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
        }
    }
}

/// Sampler configuration
#[derive(Debug, Clone)]
pub struct SamplerConfig {
    pub filter: wgpu::FilterMode,
    pub filter_min: wgpu::FilterMode,
    pub filter_mag: wgpu::FilterMode,
    pub address_mode_u: wgpu::AddressMode,
    pub address_mode_v: wgpu::AddressMode,
    pub address_mode_w: wgpu::AddressMode,
    pub mipmap_filter: wgpu::FilterMode,
    pub lod_min_clamp: f32,
    pub lod_max_clamp: f32,
    pub compare: Option<wgpu::CompareFunction>,
    pub anisotropy_clamp: u16,
    pub border_color: Option<wgpu::BorderColor>,
}

impl Default for SamplerConfig {
    fn default() -> Self {
        SamplerConfig {
            filter: wgpu::FilterMode::Nearest,
            filter_min: wgpu::FilterMode::Nearest,
            filter_mag: wgpu::FilterMode::Nearest,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mipmap_filter: wgpu::FilterMode::Nearest,
            lod_min_clamp: 0.0,
            lod_max_clamp: 32.0,
            compare: None,
            anisotropy_clamp: 1,
            border_color: None,
        }
    }
}

/// Sprite for 2D rendering
#[derive(Debug, Clone)]
pub struct Sprite {
    pub texture: Option<Texture>,
    pub position: Vec2,
    pub size: Vec2,
    pub rotation: f32,
    pub origin: Vec2,
    pub color: Color,
    pub source_rect: Option<IRect>,
    pub flip_x: bool,
    pub flip_y: bool,
    pub depth: f32,
}

impl Default for Sprite {
    fn default() -> Self {
        Sprite {
            texture: None,
            position: Vec2::ZERO,
            size: Vec2::new(100.0, 100.0),
            rotation: 0.0,
            origin: Vec2::ZERO,
            color: Color::WHITE,
            source_rect: None,
            flip_x: false,
            flip_y: false,
            depth: 0.0,
        }
    }
}

impl Sprite {
    pub fn new() -> Self {
        Sprite::default()
    }

    pub fn with_texture(mut self, texture: Texture) -> Self {
        self.texture = Some(texture);
        self
    }

    pub fn with_position(mut self, x: f32, y: f32) -> Self {
        self.position = Vec2::new(x, y);
        self
    }

    pub fn with_size(mut self, width: f32, height: f32) -> Self {
        self.size = Vec2::new(width, height);
        self
    }

    pub fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    pub fn with_rotation(mut self, rotation: f32) -> Self {
        self.rotation = rotation;
        self
    }

    pub fn with_depth(mut self, depth: f32) -> Self {
        self.depth = depth;
        self
    }

    pub fn rect(&self) -> Rect {
        Rect::new(self.position.x, self.position.y, self.size.x, self.size.y)
    }
}

/// Camera for 2D view
#[derive(Debug, Clone)]
pub struct Camera2D {
    pub position: Vec2,
    pub zoom: f32,
    pub rotation: f32,
    pub target: Vec2,
    pub offset: Vec2,
    pub smoothing: f32,
}

impl Default for Camera2D {
    fn default() -> Self {
        Camera2D {
            position: Vec2::ZERO,
            zoom: 1.0,
            rotation: 0.0,
            target: Vec2::ZERO,
            offset: Vec2::ZERO,
            smoothing: 0.0,
        }
    }
}

impl Camera2D {
    pub fn new() -> Self {
        Camera2D::default()
    }

    pub fn with_position(mut self, x: f32, y: f32) -> Self {
        self.position = Vec2::new(x, y);
        self
    }

    pub fn with_zoom(mut self, zoom: f32) -> Self {
        self.zoom = zoom.clamp(0.01, 100.0);
        self
    }

    pub fn with_rotation(mut self, rotation: f32) -> Self {
        self.rotation = rotation;
        self
    }

    pub fn follow(&mut self, target: Vec2) {
        self.target = target;
    }

    pub fn pan(&mut self, delta: Vec2) {
        self.position += delta / self.zoom;
    }

    pub fn zoom_at(&mut self, factor: f32, center: Vec2) {
        let old_zoom = self.zoom;
        self.zoom = (self.zoom * factor).clamp(0.01, 100.0);
        let zoom_delta = self.zoom / old_zoom;
        
        let world_center = self.screen_to_world(center);
        self.position = center - (center - self.position) * zoom_delta;
    }

    pub fn world_to_screen(&self, world: Vec2) -> Vec2 {
        let screen = (world - self.position) * self.zoom + self.offset;
        screen
    }

    pub fn screen_to_world(&self, screen: Vec2) -> Vec2 {
        let world = (screen - self.offset) / self.zoom + self.position;
        world
    }

    pub fn view_matrix(&self) -> Mat4 {
        Mat4::from_translation(Vec3::new(-self.position.x, -self.position.y, 0.0))
            * Mat4::from_scale(Vec3::new(self.zoom, self.zoom, 1.0))
    }

    pub fn update(&mut self, dt: f32) {
        if self.smoothing > 0.0 {
            self.position = self.position.lerp(self.target, self.smoothing * dt);
        } else {
            self.position = self.target;
        }
    }
}

/// Font handle
#[derive(Debug, Clone)]
pub struct Font {
    pub inner: ab_glyph::FontRef,
    pub scale_factor: f32,
}

impl Font {
    pub fn from_bytes(data: &[u8], scale_factor: f32) -> Result<Self, String> {
        let inner = ab_glyph::FontRef::try_from_slice(data).map_err(|e| e.to_string())?;
        Ok(Font { inner, scale_factor })
    }

    pub fn from_file(path: &Path, scale_factor: f32) -> Result<Self, String> {
        let data = std::fs::read(path).map_err(|e| e.to_string())?;
        Self::from_bytes(&data, scale_factor)
    }

    pub fn text_width(&self, text: &str) -> f32 {
        let mut width = 0.0f32;
        let mut last_x = 0.0f32;
        
        for c in text.chars() {
            if let Some(glyph_id) = self.inner.glyph_id(c).into() {
                let glyph = self.inner.glyph(glyph_id);
                let h_advance = self.inner.h_advance(glyph_id);
                
                let x_pos = self.inner.glyph_position(glyph_id).x;
                if last_x > 0.0 {
                    width += (x_pos - last_x).max(0.0);
                }
                last_x = x_pos + h_advance;
                width = width.max(last_x);
            }
        }
        
        width * self.scale_factor
    }
}

/// Glyph data for text rendering
#[derive(Debug, Clone)]
struct Glyph {
    texture: Texture,
    uv: Rect,
    size: Vec2,
    bearing: Vec2,
    advance: f32,
}

/// Text renderer with SDF support
pub struct TextRenderer {
    fonts: HashMap<String, Font>,
    glyph_cache: HashMap<(String, char), Glyph>,
    device: Arc<Device>,
    queue: Arc<Queue>,
}

impl TextRenderer {
    pub fn new(device: Arc<Device>, queue: Arc<Queue>) -> Self {
        TextRenderer {
            fonts: HashMap::new(),
            glyph_cache: HashMap::new(),
            device,
            queue,
        }
    }

    pub fn add_font(&mut self, name: &str, font: Font) {
        self.fonts.insert(name.to_string(), font);
    }

    pub fn get_text_width(&self, font_name: &str, text: &str) -> f32 {
        self.fonts
            .get(font_name)
            .map(|f| f.text_width(text))
            .unwrap_or(0.0)
    }
}

/// Particle for particle systems
#[derive(Debug, Clone)]
pub struct Particle {
    pub position: Vec2,
    pub velocity: Vec2,
    pub acceleration: Vec2,
    pub color: Color,
    pub size: f32,
    pub life: f32,
    pub max_life: f32,
    pub rotation: f32,
    pub rotation_speed: f32,
}

impl Particle {
    pub fn new() -> Self {
        Particle {
            position: Vec2::ZERO,
            velocity: Vec2::ZERO,
            acceleration: Vec2::ZERO,
            color: Color::WHITE,
            size: 10.0,
            life: 1.0,
            max_life: 1.0,
            rotation: 0.0,
            rotation_speed: 0.0,
        }
    }

    pub fn with_position(mut self, x: f32, y: f32) -> Self {
        self.position = Vec2::new(x, y);
        self
    }

    pub fn with_velocity(mut self, vx: f32, vy: f32) -> Self {
        self.velocity = Vec2::new(vx, vy);
        self
    }

    pub fn with_life(mut self, life: f32) -> Self {
        self.life = life;
        self.max_life = life;
        self
    }

    pub fn update(&mut self, dt: f32) {
        self.velocity += self.acceleration * dt;
        self.position += self.velocity * dt;
        self.rotation += self.rotation_speed * dt;
        self.life -= dt;
    }

    pub fn is_alive(&self) -> bool {
        self.life > 0.0
    }

    pub fn alpha(&self) -> f32 {
        (self.life / self.max_life).clamp(0.0, 1.0)
    }
}

impl Default for Particle {
    fn default() -> Self {
        Self::new()
    }
}

/// Particle system
pub struct ParticleSystem {
    particles: Vec<Particle>,
    max_particles: usize,
}

impl ParticleSystem {
    pub fn new(max_particles: usize) -> Self {
        ParticleSystem {
            particles: Vec::with_capacity(max_particles),
            max_particles,
        }
    }

    pub fn emit(&mut self, particle: Particle) {
        if self.particles.len() < self.max_particles {
            self.particles.push(particle);
        }
    }

    pub fn emit_burst(&mut self, position: Vec2, count: usize, config: &ParticleConfig) {
        for _ in 0..count {
            let angle = rand::random::<f32>() * std::f32::consts::TAU;
            let speed = config.min_speed + rand::random::<f32>() * (config.max_speed - config.min_speed);
            let particle = Particle::new()
                .with_position(position.x, position.y)
                .with_velocity(angle.cos() * speed, angle.sin() * speed)
                .with_life(config.life);
            self.emit(particle);
        }
    }

    pub fn update(&mut self, dt: f32) {
        for particle in &mut self.particles {
            particle.update(dt);
        }
        self.particles.retain(|p| p.is_alive());
    }

    pub fn clear(&mut self) {
        self.particles.clear();
    }

    pub fn particles(&self) -> &[Particle] {
        &self.particles
    }

    pub fn len(&self) -> usize {
        self.particles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.particles.is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct ParticleConfig {
    pub min_speed: f32,
    pub max_speed: f32,
    pub life: f32,
    pub size: f32,
}

impl Default for ParticleConfig {
    fn default() -> Self {
        ParticleConfig {
            min_speed: 50.0,
            max_speed: 150.0,
            life: 1.0,
            size: 10.0,
        }
    }
}

/// Nine-patch for 9-slice scaling
#[derive(Debug, Clone)]
pub struct NinePatch {
    pub texture: Texture,
    pub patches: [Rect; 9],
    pub source_rect: IRect,
}

impl NinePatch {
    pub fn new(texture: Texture, left: i32, right: i32, top: i32, bottom: i32) -> Self {
        let width = texture.width as i32;
        let height = texture.height as i32;

        let source_rect = IRect::new(0, 0, width, height);
        
        // Calculate patch bounds
        let patches = [
            // Top-left
            Rect::new(0.0, 0.0, left as f32, top as f32),
            // Top
            Rect::new(left as f32, 0.0, (width - left - right) as f32, top as f32),
            // Top-right
            Rect::new((width - right) as f32, 0.0, right as f32, top as f32),
            // Left
            Rect::new(0.0, top as f32, left as f32, (height - top - bottom) as f32),
            // Center
            Rect::new(left as f32, top as f32, (width - left - right) as f32, (height - top - bottom) as f32),
            // Right
            Rect::new((width - right) as f32, top as f32, right as f32, (height - top - bottom) as f32),
            // Bottom-left
            Rect::new(0.0, (height - bottom) as f32, left as f32, bottom as f32),
            // Bottom
            Rect::new(left as f32, (height - bottom) as f32, (width - left - right) as f32, bottom as f32),
            // Bottom-right
            Rect::new((width - right) as f32, (height - bottom) as f32, right as f32, bottom as f32),
        ];

        NinePatch {
            texture,
            patches,
            source_rect,
        }
    }
}

/// Render context for drawing
pub struct RenderContext<'a> {
    encoder: &'a mut CommandEncoder,
    device: &'a Device,
    queue: &'a Queue,
}

impl<'a> RenderContext<'a> {
    pub fn new(encoder: &'a mut CommandEncoder, device: &'a Device, queue: &'a Queue) -> Self {
        RenderContext {
            encoder,
            device,
            queue,
        }
    }

    /// Clear the screen with a color
    pub fn clear(&mut self, color: Color) {
        self.encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("clear"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: todo!(),
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Some(color.to_wgpu_color())),
                        store: true,
                    },
                })],
                depth_stencil_attachment: None,
            });
    }
}

/// Main renderer struct
pub struct Renderer {
    device: Device,
    queue: Queue,
    surface: Surface,
    config: SurfaceConfiguration,
    size: winit::dpi::PhysicalSize<u32>,
    
    // Render pipelines
    sprite_pipeline: RenderPipeline,
    shape_pipeline: RenderPipeline,
    text_pipeline: RenderPipeline,
    
    // Resources
    texture_bind_group_layout: BindGroupLayout,
    sampler: Sampler,
    uniform_bind_group_layout: BindGroupLayout,
    
    // Sprite batching
    sprite_batch: SpriteBatch,
    
    // Camera
    camera: Camera2D,
    
    // Debug renderer
    debug_renderer: DebugRenderer,
    
    // Text renderer
    text_renderer: TextRenderer,
    
    // Particle system
    particle_system: ParticleSystem,
    
    // Frame counter
    frame_count: u64,
}

impl Renderer {
    /// Initialize renderer with a window
    pub async fn new(window: &winit::window::Window) -> Result<Self, String> {
        let size = window.inner_size();
        
        // Create instance and adapter
        let instance = Instance::new(wgpu::InstanceDescriptor::default());
        let surface = unsafe { instance.create_surface(window).map_err(|e| e.to_string())? };
        let adapter = instance
            .request_adapter(&RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
                compatible_surface: Some(&surface),
            })
            .await
            .ok_or("Failed to get adapter")?;

        // Create device and queue
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("renderer"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::default(),
                },
                None,
            )
            .await
            .map_err(|e| e.to_string())?;

        // Configure surface
        let config = SurfaceConfiguration {
            usage: TextureUsages::RENDER_ATTACHMENT,
            format: surface.get_capabilities(&adapter).formats[0],
            width: size.width,
            height: size.height,
            present_mode: PresentMode::Fifo,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
        };
        surface.configure(&device, &config);

        // Create bind group layouts
        let texture_bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("texture_bind_group"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let uniform_bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("uniform_bind_group"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        // Create default sampler
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("default_sampler"),
            ..Default::default()
        });

        // Create shaders (using inline WGSL for now)
        let sprite_shader = create_sprite_shader(&device);
        let shape_shader = create_shape_shader(&device);
        
        // Create pipelines
        let sprite_pipeline = create_sprite_pipeline(
            &device,
            &texture_bind_group_layout,
            &uniform_bind_group_layout,
            config.format,
        );
        
        let shape_pipeline = create_shape_pipeline(
            &device,
            &uniform_bind_group_layout,
            config.format,
        );
        
        let text_pipeline = create_text_pipeline(
            &device,
            &texture_bind_group_layout,
            &uniform_bind_group_layout,
            config.format,
        );

        Ok(Renderer {
            device,
            queue,
            surface,
            config,
            size,
            sprite_pipeline,
            shape_pipeline,
            text_pipeline,
            texture_bind_group_layout,
            sampler,
            uniform_bind_group_layout,
            sprite_batch: SpriteBatch::new(1000),
            camera: Camera2D::new(),
            debug_renderer: DebugRenderer::new(),
            text_renderer: TextRenderer::new(Arc::new(device.clone()), Arc::new(queue.clone())),
            particle_system: ParticleSystem::new(10000),
            frame_count: 0,
        })
    }

    /// Resize the renderer
    pub fn resize(&mut self, width: u32, height: u32) {
        self.size = winit::dpi::PhysicalSize::new(width, height);
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    /// Begin a new frame
    pub fn begin_frame(&mut self) -> CommandEncoder {
        self.frame_count += 1;
        self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("frame_encoder"),
        })
    }

    /// End frame and present
    pub fn end_frame(&mut self, encoder: CommandEncoder) {
        self.queue.submit(std::iter::once(encoder.finish()));
        self.surface.present();
    }

    /// Get the renderer's device
    pub fn device(&self) -> &Device {
        &self.device
    }

    /// Get the renderer's queue
    pub fn queue(&self) -> &Queue {
        &self.queue
    }

    // === Drawing Methods ===

    /// Draw a sprite
    pub fn draw_sprite(&mut self, sprite: &Sprite) {
        self.sprite_batch.add(sprite.clone());
    }

    /// Draw a rectangle
    pub fn draw_rect(&mut self, rect: Rect, color: Color) {
        self.debug_renderer.add_rect(rect, color);
    }

    /// Draw a line
    pub fn draw_line(&mut self, start: Vec2, end: Vec2, color: Color, thickness: f32) {
        self.debug_renderer.add_line(start, end, color, thickness);
    }

    /// Draw a circle
    pub fn draw_circle(&mut self, center: Vec2, radius: f32, color: Color) {
        self.debug_renderer.add_circle(center, radius, color);
    }

    /// Draw text
    pub fn draw_text(&mut self, text: &str, position: Vec2, color: Color) {
        // Text rendering would use the text renderer
    }

    /// Flush all batched sprites
    pub fn flush_sprites(&mut self, encoder: &mut CommandEncoder) {
        // Flush sprite batch to encoder
        let sprites = std::mem::take(&mut self.sprite_batch.sprites);
        for sprite in sprites {
            self.sprite_batch.sprites.push(sprite);
        }
        self.sprite_batch.flush(encoder, &self.device, &self.queue, &self.sprite_pipeline);
    }

    /// Flush debug shapes
    pub fn flush_debug(&mut self, encoder: &mut CommandEncoder) {
        self.debug_renderer.flush(encoder, &self.device, &self.queue, &self.shape_pipeline);
    }

    /// Get camera reference
    pub fn camera(&mut self) -> &mut Camera2D {
        &mut self.camera
    }

    /// Get particle system reference
    pub fn particles(&mut self) -> &mut ParticleSystem {
        &mut self.particle_system
    }

    /// Get text renderer reference
    pub fn text(&mut self) -> &mut TextRenderer {
        &mut self.text_renderer
    }

    /// Get frame counter
    pub fn frame(&self) -> u64 {
        self.frame_count
    }

    /// Get window size
    pub fn size(&self) -> (u32, u32) {
        (self.size.width, self.size.height)
    }
}

/// Sprite batch for efficient rendering
pub struct SpriteBatch {
    sprites: Vec<Sprite>,
    max_sprites: usize,
    vertex_data: Vec<SpriteVertex>,
    index_data: Vec<u32>,
}

impl SpriteBatch {
    pub fn new(max_sprites: usize) -> Self {
        SpriteBatch {
            sprites: Vec::with_capacity(max_sprites),
            max_sprites,
            vertex_data: Vec::with_capacity(max_sprites * 4),
            index_data: Vec::with_capacity(max_sprites * 6),
        }
    }

    pub fn add(&mut self, sprite: Sprite) {
        if self.sprites.len() < self.max_sprites {
            self.sprites.push(sprite);
        }
    }

    pub fn clear(&mut self) {
        self.sprites.clear();
        self.vertex_data.clear();
        self.index_data.clear();
    }

    pub fn len(&self) -> usize {
        self.sprites.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sprites.is_empty()
    }

    pub fn flush(&mut self, encoder: &mut CommandEncoder, device: &Device, queue: &Queue, pipeline: &RenderPipeline) {
        if self.sprites.is_empty() {
            return;
        }

        // Build vertex and index data from sprites
        let base_index = self.vertex_data.len() as u32;
        
        for sprite in &self.sprites {
            let color = sprite.color.to_vec4();
            let pos = sprite.position;
            let size = sprite.size;
            let origin = sprite.origin;
            
            // Apply transform
            let cos_r = sprite.rotation.cos();
            let sin_r = sprite.rotation.sin();
            
            let corners = [
                (-origin.x, -origin.y),
                (size.x - origin.x, -origin.y),
                (size.x - origin.x, size.y - origin.y),
                (-origin.x, size.y - origin.y),
            ];
            
            let uvs = if let Some(rect) = sprite.source_rect {
                [
                    (rect.x as f32, rect.y as f32),
                    ((rect.x + rect.width) as f32, rect.y as f32),
                    ((rect.x + rect.width) as f32, (rect.y + rect.height) as f32),
                    (rect.x as f32, (rect.y + rect.height) as f32),
                ]
            } else {
                [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
            };
            
            for (i, (cx, cy)) in corners.iter().enumerate() {
                let rx = cx * cos_r - cy * sin_r;
                let ry = cx * sin_r + cy * cos_r;
                
                self.vertex_data.push(SpriteVertex {
                    position: [pos.x + rx, pos.y + ry],
                    color,
                    uv: [uvs[i].0, uvs[i].1],
                });
            }
            
            let idx = base_index + self.vertex_data.len() as u32 - 4;
            self.index_data.extend_from_slice(&[
                idx, idx + 1, idx + 2,
                idx, idx + 2, idx + 3,
            ]);
        }

        // Create buffers and render
        // ... (buffer creation and render pass would go here)
        
        self.clear();
    }
}

/// Sprite vertex format
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct SpriteVertex {
    position: [f32; 2],
    color: [f32; 4],
    uv: [f32; 2],
}

/// Debug renderer for shapes
pub struct DebugRenderer {
    shapes: Vec<DebugShape>,
}

#[derive(Debug, Clone)]
enum DebugShape {
    Rect(Rect, Color),
    Line(Vec2, Vec2, Color, f32),
    Circle(Vec2, f32, Color),
}

impl DebugRenderer {
    pub fn new() -> Self {
        DebugRenderer {
            shapes: Vec::new(),
        }
    }

    pub fn add_rect(&mut self, rect: Rect, color: Color) {
        self.shapes.push(DebugShape::Rect(rect, color));
    }

    pub fn add_line(&mut self, start: Vec2, end: Vec2, color: Color, thickness: f32) {
        self.shapes.push(DebugShape::Line(start, end, color, thickness));
    }

    pub fn add_circle(&mut self, center: Vec2, radius: f32, color: Color) {
        self.shapes.push(DebugShape::Circle(center, radius, color));
    }

    pub fn clear(&mut self) {
        self.shapes.clear();
    }

    pub fn flush(&mut self, encoder: &mut CommandEncoder, device: &Device, queue: &Queue, pipeline: &RenderPipeline) {
        // Convert shapes to geometry and render
        // ... (debug shape rendering would go here)
        self.clear();
    }
}

impl Default for DebugRenderer {
    fn default() -> Self {
        Self::new()
    }
}

/// Create sprite shader module
fn create_sprite_shader(device: &Device) -> ShaderModule {
    let source = r#"
        struct Uniforms {
            view_proj: mat4x4<f32>,
        }
        @group(1) @binding(0) var<uniform> uniforms: Uniforms;
        
        struct VertexInput {
            @location(0) position: vec2<f32>,
            @location(1) color: vec4<f32>,
            @location(2) uv: vec2<f32>,
        }
        
        struct VertexOutput {
            @builtin(position) clip_position: vec4<f32>,
            @location(0) color: vec4<f32>,
            @location(1) uv: vec2<f32>,
        }
        
        @vertex
        fn vertex_main(input: VertexInput) -> VertexOutput {
            var output: VertexOutput;
            output.clip_position = uniforms.view_proj * vec4<f32>(input.position, 0.0, 1.0);
            output.color = input.color;
            output.uv = input.uv;
            return output;
        }
        
        @group(0) @binding(0) var texture: texture_2d<f32>;
        @group(0) @binding(1) var texture_sampler: sampler;
        
        @fragment
        fn fragment_main(input: VertexOutput) -> @location(0) vec4<f32> {
            let tex_color = textureSample(texture, texture_sampler, input.uv);
            return tex_color * input.color;
        }
    "#;
    
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("sprite_shader"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

/// Create shape shader module
fn create_shape_shader(device: &Device) -> ShaderModule {
    let source = r#"
        struct Uniforms {
            view_proj: mat4x4<f32>,
        }
        @group(1) @binding(0) var<uniform> uniforms: Uniforms;
        
        struct VertexInput {
            @location(0) position: vec2<f32>,
            @location(1) color: vec4<f32>,
        }
        
        struct VertexOutput {
            @builtin(position) clip_position: vec4<f32>,
            @location(0) color: vec4<f32>,
        }
        
        @vertex
        fn vertex_main(input: VertexInput) -> VertexOutput {
            var output: VertexOutput;
            output.clip_position = uniforms.view_proj * vec4<f32>(input.position, 0.0, 1.0);
            output.color = input.color;
            return output;
        }
        
        @fragment
        fn fragment_main(input: VertexOutput) -> @location(0) vec4<f32> {
            return input.color;
        }
    "#;
    
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("shape_shader"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

/// Create sprite pipeline
fn create_sprite_pipeline(
    device: &Device,
    texture_layout: &BindGroupLayout,
    uniform_layout: &BindGroupLayout,
    format: TextureFormat,
) -> RenderPipeline {
    let shader = create_sprite_shader(device);
    
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("sprite_pipeline_layout"),
        bind_group_layouts: &[texture_layout, uniform_layout],
        push_constant_ranges: &[],
    });
    
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("sprite_pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: "vertex_main",
            buffers: &[
                wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<SpriteVertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x2,
                            offset: 0,
                            shader_location: 0,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x4,
                            offset: 8,
                            shader_location: 1,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x2,
                            offset: 24,
                            shader_location: 2,
                        },
                    ],
                },
            ],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: "fragment_main",
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
    })
}

/// Create shape pipeline
fn create_shape_pipeline(
    device: &Device,
    uniform_layout: &BindGroupLayout,
    format: TextureFormat,
) -> RenderPipeline {
    let shader = create_shape_shader(device);
    
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("shape_pipeline_layout"),
        bind_group_layouts: &[uniform_layout],
        push_constant_ranges: &[],
    });
    
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("shape_pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: "vertex_main",
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: "fragment_main",
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
    })
}

/// Create text pipeline
fn create_text_pipeline(
    device: &Device,
    texture_layout: &BindGroupLayout,
    uniform_layout: &BindGroupLayout,
    format: TextureFormat,
) -> RenderPipeline {
    // Text uses the same pipeline as sprites (MSDF rendering)
    create_sprite_pipeline(device, texture_layout, uniform_layout, format)
}

/// Texture atlas for sprite sheets
pub struct TextureAtlas {
    texture: Texture,
    regions: HashMap<String, IRect>,
    tile_width: u32,
    tile_height: u32,
}

impl TextureAtlas {
    pub fn new(texture: Texture, tile_width: u32, tile_height: u32) -> Self {
        TextureAtlas {
            texture,
            regions: HashMap::new(),
            tile_width,
            tile_height,
        }
    }

    pub fn add_region(&mut self, name: &str, x: i32, y: i32, width: i32, height: i32) {
        self.regions.insert(
            name.to_string(),
            IRect::new(x, y, width, height),
        );
    }

    pub fn get_region(&self, name: &str) -> Option<IRect> {
        self.regions.get(name).copied()
    }

    pub fn get_tile(&self, index: usize) -> Option<IRect> {
        let cols = self.texture.width / self.tile_width;
        if cols == 0 {
            return None;
        }
        let x = (index % cols as usize) as i32 * self.tile_width as i32;
        let y = (index / cols as usize) as i32 * self.tile_height as i32;
        Some(IRect::new(x, y, self.tile_width as i32, self.tile_height as i32))
    }

    pub fn texture(&self) -> &Texture {
        &self.texture
    }
}

/// Render target (framebuffer)
pub struct RenderTarget {
    texture: Texture,
    view: TextureView,
    width: u32,
    height: u32,
}

impl RenderTarget {
    pub fn new(device: &Device, width: u32, height: u32) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("render_target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        RenderTarget {
            texture: Texture {
                handle: Arc::new(texture),
                view: Arc::new(view.clone()),
                width,
                height,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
            },
            view,
            width,
            height,
        }
    }

    pub fn texture(&self) -> &Texture {
        &self.texture
    }

    pub fn view(&self) -> &TextureView {
        &self.view
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn resize(&mut self, device: &Device, width: u32, height: u32) {
        *self = RenderTarget::new(device, width, height);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_color_operations() {
        let c1 = Color::rgb(1.0, 0.0, 0.0);
        let c2 = Color::rgb(0.0, 1.0, 0.0);
        let blended = c1.lerp(c2, 0.5);
        
        assert!((blended.r - 0.5).abs() < 0.01);
        assert!((blended.g - 0.5).abs() < 0.01);
        assert!((blended.b - 0.0).abs() < 0.01);
    }

    #[test]
    fn test_rect_operations() {
        let r1 = Rect::new(0.0, 0.0, 100.0, 100.0);
        let r2 = Rect::new(50.0, 50.0, 100.0, 100.0);
        
        assert!(r1.intersects(&r2));
        assert!(!r1.contains_point(150.0, 150.0));
    }

    #[test]
    fn test_sprite_batch() {
        let mut batch = SpriteBatch::new(100);
        batch.add(Sprite::new());
        batch.add(Sprite::new());
        assert_eq!(batch.len(), 2);
    }

    #[test]
    fn test_particle_system() {
        let mut system = ParticleSystem::new(100);
        system.emit(Particle::new());
        assert_eq!(system.len(), 1);
        
        system.update(1.0);
        assert!(system.is_empty());
    }
}
