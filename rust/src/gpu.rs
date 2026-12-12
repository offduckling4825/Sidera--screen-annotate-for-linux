//! Optional wgpu presentation and whiteboard rendering.
//!
//! tiny-skia remains the source of truth for ink and UI rasterisation. When a
//! GPU surface is available this module uploads those dirty regions as a texture
//! and draws the whiteboard background, grid and conic section in a shader.
//! Every failure is recoverable: the caller drops the presenter and keeps the
//! existing tiny-skia path.
// Copyright (C) 2026 Carl_Jin   GNU GPL v3

#[cfg(unix)]
use std::ffi::c_void;
#[cfg(unix)]
use std::num::NonZeroU32;
#[cfg(unix)]
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Arc;

#[cfg(unix)]
use raw_window_handle::{DisplayHandle, HandleError, HasDisplayHandle};
use raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use tiny_skia::Pixmap;

fn perf_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SIDERA_PERF").is_some())
}

#[derive(Clone, Debug)]
pub struct BoardUniforms {
    pub data: [f32; 32],
    pub whiteboard: bool,
}

impl BoardUniforms {
    /// Build the shader uniforms for the current whiteboard page.
    ///
    /// All lengths passed to the shader are physical pixels, so fractional
    /// display scaling does not change the line weight.
    pub fn from_app(app: &crate::app::App) -> Option<Self> {
        if !app.whiteboard {
            return None;
        }
        let coord = app.coord.unwrap_or_else(|| {
            crate::app::CoordGuide::new(app.screen_w, app.screen_h, crate::app::ConicKind::None, crate::app::ConicDirection::Horizontal)
        });
        let dpr = app.scale.max(0.01) as f32;
        let (mut u0, mut u1, mut v0, mut v1) = crate::conic::visible_bounds(
            &coord,
            0.0,
            0.0,
            app.screen_w as f32,
            app.screen_h as f32,
        );
        if coord.conic == crate::app::ConicKind::None {
            let extent = 20.0 * crate::conic::size_scale(coord.size);
            u0 = u0.max(-extent);
            u1 = u1.min(extent);
            v0 = v0.max(-extent);
            v1 = v1.min(extent);
        }
        let mut step = if coord.scale >= 28.0 {
            1.0
        } else if coord.scale >= 14.0 {
            2.0
        } else if coord.scale >= 7.0 {
            5.0
        } else {
            10.0
        };
        let max_lines = if coord.editing { 80.0 } else { 110.0 };
        while (u1 - u0) / step > max_lines || (v1 - v0) / step > max_lines {
            step *= 2.0;
        }
        let (sin, cos) = coord.rotation.sin_cos();
        let palette = crate::ui::board_palette(app);
        let bg = app.whiteboard_bg_color();
        let grid = palette.muted;
        let axis = palette.text;
        let curve = palette.accent;

        let (kind, a, b, direction) = match coord.conic {
            crate::app::ConicKind::None => (0.0, 1.0, 1.0, 0.0),
            crate::app::ConicKind::Ellipse => {
                let (a, b) = crate::conic::ellipse_axes(coord.shape, coord.size);
                if coord.direction == crate::app::ConicDirection::Vertical {
                    (1.0, b, a, 0.0)
                } else {
                    (1.0, a, b, 0.0)
                }
            }
            crate::app::ConicKind::Hyperbola => {
                let (a, b) = crate::conic::hyperbola_axes(coord.shape, coord.size);
                if coord.direction == crate::app::ConicDirection::Vertical {
                    (2.0, b, a, 0.0)
                } else {
                    (2.0, a, b, 0.0)
                }
            }
            crate::app::ConicKind::Parabola => {
                let p = crate::conic::parabola_p(coord.shape, coord.size);
                let direction = match coord.direction {
                    crate::app::ConicDirection::Up => 1.0,
                    crate::app::ConicDirection::Down => 2.0,
                    crate::app::ConicDirection::Right => 3.0,
                    crate::app::ConicDirection::Left => 4.0,
                    _ => 1.0,
                };
                (3.0, p, p, direction)
            }
        };

        let mut data = [0.0f32; 32];
        data[0] = app.screen_w as f32 * dpr;
        data[1] = app.screen_h as f32 * dpr;
        data[2] = coord.origin_x * dpr;
        data[3] = coord.origin_y * dpr;
        data[4] = sin;
        data[5] = cos;
        data[6] = coord.scale * dpr;
        data[7] = step;
        data[8..12].copy_from_slice(&rgba_color(bg, 255));
        data[12..16].copy_from_slice(&rgba_rgb(grid, 70));
        data[16..20].copy_from_slice(&rgba_rgb(axis, 190));
        data[20..24].copy_from_slice(&rgba_rgb(curve, 255));
        data[24] = kind;
        data[25] = a;
        data[26] = b;
        data[27] = direction;
        data[28] = 1.0;
        data[29] = 1.8 * dpr;
        data[30] = 2.0 * dpr;
        data[31] = dpr;

        Some(Self { data, whiteboard: true })
    }
}

fn rgba_color(color: tiny_skia::Color, alpha: u8) -> [f32; 4] {
    [
        color.red(),
        color.green(),
        color.blue(),
        color.alpha() * (alpha as f32 / 255.0),
    ]
}

fn rgba_rgb(rgb: u32, alpha: u8) -> [f32; 4] {
    [
        ((rgb >> 16) & 255) as f32 / 255.0,
        ((rgb >> 8) & 255) as f32 / 255.0,
        (rgb & 255) as f32 / 255.0,
        alpha as f32 / 255.0,
    ]
}

#[cfg(unix)]
#[derive(Debug)]
struct DisplaySource(RawDisplayHandle);
// Raw handles are plain pointers owned by the windowing backend and are only
// used while the process runs on the main thread.
#[cfg(unix)]
unsafe impl Send for DisplaySource {}
#[cfg(unix)]
unsafe impl Sync for DisplaySource {}
#[cfg(unix)]
impl HasDisplayHandle for DisplaySource {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        unsafe { Ok(DisplayHandle::borrow_raw(self.0)) }
    }
}

#[derive(Clone)]
struct BackendChoice {
    name: &'static str,
    backend: wgpu::Backends,
}

#[cfg(unix)]
impl crate::app::RenderBackend {
    /// Auto intentionally tries OpenGL first: old Mesa/RADV X11 present
    /// paths (common on domestic systems) are often slower than GL here.
    fn order(self) -> [wgpu::Backends; 2] {
        match self {
            Self::Auto | Self::OpenGl => [wgpu::Backends::GL, wgpu::Backends::VULKAN],
            Self::Vulkan => [wgpu::Backends::VULKAN, wgpu::Backends::GL],
        }
    }
}

const BACKEND_VULKAN: u8 = 1;
const BACKEND_GL: u8 = 2;
static AVAILABLE_BACKENDS: AtomicU8 = AtomicU8::new(0);

pub fn available_backends() -> u8 {
    AVAILABLE_BACKENDS.load(Ordering::Relaxed)
}

pub fn backends_available() -> (bool, bool) {
    let bits = available_backends();
    (bits & BACKEND_VULKAN != 0, bits & BACKEND_GL != 0)
}

pub fn both_backends_available() -> bool {
    available_backends() == (BACKEND_VULKAN | BACKEND_GL)
}

#[derive(Clone, Debug)]
pub struct GpuInfo {
    pub api: &'static str,
    pub name: String,
    pub device_type: String,
}

impl GpuInfo {
    pub fn label(&self) -> String {
        format!("wgpu/{} · {} · {}", self.api, self.name, self.device_type)
    }
}

pub struct Presenter {
    surface: wgpu::Surface<'static>,
    _instance: wgpu::Instance,
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter: wgpu::Adapter,
    config: wgpu::SurfaceConfiguration,
    info: GpuInfo,
    board_pipeline: wgpu::RenderPipeline,
    quad_pipeline: wgpu::RenderPipeline,
    board_bind: wgpu::BindGroup,
    ink_bind: wgpu::BindGroup,
    ui_bind: wgpu::BindGroup,
    quad_layout: wgpu::BindGroupLayout,
    board_buffer: wgpu::Buffer,
    ink: wgpu::Texture,
    ink_view: wgpu::TextureView,
    ui: wgpu::Texture,
    ui_view: wgpu::TextureView,
    width: u32,
    height: u32,
    board_on: bool,
    last_board: Option<[f32; 32]>,
    error: Arc<AtomicBool>,
    dirty: bool,
    failed: bool,
    #[cfg(unix)]
    _xcb: Option<XcbConnection>,
}

#[cfg(unix)]
struct XcbConnection {
    conn: x11rb::xcb_ffi::XCBConnection,
    screen: i32,
}

#[cfg(unix)]
impl XcbConnection {
    fn open() -> Option<Self> {
        let (conn, screen) = x11rb::xcb_ffi::XCBConnection::connect(None).ok()?;
        Some(Self { conn, screen: screen as i32 })
    }
    fn display_handle(&self) -> Option<RawDisplayHandle> {
        let ptr = NonNull::new(self.conn.get_raw_xcb_connection())?;
        Some(RawDisplayHandle::Xcb(raw_window_handle::XcbDisplayHandle::new(Some(ptr), self.screen)))
    }
}

const SHADER: &str = r#"
struct Board {
    screen_origin: vec4<f32>,
    rot_scale: vec4<f32>,
    bg: vec4<f32>,
    grid: vec4<f32>,
    axis: vec4<f32>,
    curve: vec4<f32>,
    conic: vec4<f32>,
    flags: vec4<f32>,
};

@group(0) @binding(0) var<uniform> board: Board;
@group(0) @binding(0) var canvas_tex: texture_2d<f32>;
@group(0) @binding(1) var canvas_sampler: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let p = positions[index];
    var out: VsOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>((p.x + 1.0) * 0.5, (1.0 - p.y) * 0.5);
    return out;
}

fn world(p: vec2<f32>) -> vec2<f32> {
    let d = (p - board.screen_origin.zw) / board.rot_scale.z;
    let s = board.rot_scale.x;
    let c = board.rot_scale.y;
    return vec2<f32>(d.x * c + d.y * s, d.x * s - d.y * c);
}

fn line_alpha(coord: f32) -> f32 {
    // Distance to the nearest grid line in physical pixels.
    let step = board.rot_scale.w;
    let px = abs(fract(coord / step + 0.5) - 0.5) * step * board.rot_scale.z;
    let aa = max(fwidth(coord) * board.rot_scale.z, 1.0);
    return 1.0 - smoothstep(0.5 - aa * 0.5, 0.5 + aa * 0.5, px);
}

fn axis_alpha(coord: f32) -> f32 {
    let px = abs(coord) * board.rot_scale.z;
    let half = board.flags.y * 0.5;
    let aa = max(fwidth(coord) * board.rot_scale.z, 1.0);
    return 1.0 - smoothstep(half - aa * 0.5, half + aa * 0.5, px);
}

fn conic_f(p: vec2<f32>) -> f32 {
    let kind = board.conic.x;
    let a = max(board.conic.y, 0.0001);
    let b = max(board.conic.z, 0.0001);
    if (kind < 1.5) {
        return p.x * p.x / (a * a) + p.y * p.y / (b * b) - 1.0;
    }
    if (kind < 2.5) {
        return p.x * p.x / (a * a) - p.y * p.y / (b * b) - 1.0;
    }
    let d = board.conic.w;
    if (d < 1.5) { return p.y - p.x * p.x / (4.0 * a); }
    if (d < 2.5) { return p.y + p.x * p.x / (4.0 * a); }
    if (d < 3.5) { return p.x - p.y * p.y / (4.0 * a); }
    return p.x + p.y * p.y / (4.0 * a);
}

fn conic_alpha(p: vec2<f32>) -> f32 {
    if (board.conic.x < 0.5) { return 0.0; }
    let f = conic_f(p);
    let g = vec2<f32>(dpdx(f), dpdy(f));
    let px = abs(f) / max(length(g), 0.000001);
    let half = board.flags.z * 0.5;
    let aa = max(fwidth(f) / max(length(g), 0.000001), 1.0);
    return 1.0 - smoothstep(half - aa * 0.5, half + aa * 0.5, px);
}

@fragment
fn fs_board(in: VsOut) -> @location(0) vec4<f32> {
    let p = in.pos.xy;
    let w = world(p);
    var color = board.bg.rgb;
    let grid = line_alpha(w.x) + line_alpha(w.y) - line_alpha(w.x) * line_alpha(w.y);
    color = mix(color, board.grid.rgb, clamp(grid, 0.0, 1.0) * board.grid.a);
    let ax = max(axis_alpha(w.x), axis_alpha(w.y));
    color = mix(color, board.axis.rgb, ax * board.axis.a);
    let c = conic_alpha(w);
    color = mix(color, board.curve.rgb, c * board.curve.a);
    return vec4<f32>(color, 1.0);
}

@fragment
fn fs_quad(in: VsOut) -> @location(0) vec4<f32> {
    return textureSample(canvas_tex, canvas_sampler, in.uv);
}
"#;

impl Presenter {
    pub fn info(&self) -> &GpuInfo {
        &self.info
    }

    pub fn active(&self) -> bool {
        !self.failed
    }

    pub fn set_board(&mut self, board: Option<BoardUniforms>) {
        let data = board.as_ref().map(|board| board.data);
        if self.board_on != board.is_some() || self.last_board != data {
            self.board_on = board.is_some();
            if let Some(board) = board {
                self.queue.write_buffer(&self.board_buffer, 0, bytemuck::cast_slice(&board.data));
            }
            self.last_board = data;
            self.dirty = true;
        }
    }

    fn upload_rect(
        &self,
        texture: &wgpu::Texture,
        data: &[u8],
        src_w: usize,
        src_x: usize,
        src_y: usize,
        dst_x: usize,
        dst_y: usize,
        w: usize,
        h: usize,
    ) {
        if w == 0 || h == 0 {
            return;
        }
        let row_bytes = w * 4;
        // Some GL/EGL backends are sensitive to the staging row pitch. Pad to
        // COPY_BYTES_PER_ROW_ALIGNMENT even though Queue::write_texture is
        // documented not to require it; Vulkan accepts both forms.
        let row_pitch = (row_bytes + 255) & !255;
        let mut upload = Vec::with_capacity(row_pitch * h);
        for row in 0..h {
            let start = ((src_y + row) * src_w + src_x) * 4;
            upload.extend_from_slice(&data[start..start + row_bytes]);
            upload.resize(upload.len() + (row_pitch - row_bytes), 0);
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x: dst_x as u32, y: dst_y as u32, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &upload,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row_pitch as u32),
                rows_per_image: Some(h as u32),
            },
            wgpu::Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
        );
    }

    /// Upload a combined CPU-composited region into the ink texture. This is
    /// the conservative path used until the two-layer uploader is verified on
    /// all classroom GPUs.
    pub fn present(&mut self, pm: &Pixmap, x: i32, y: i32) {
        if self.failed || self.error.load(Ordering::Relaxed) || pm.width() == 0 || pm.height() == 0 {
            self.failed |= self.error.load(Ordering::Relaxed);
            return;
        }
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + pm.width() as i32).min(self.width as i32);
        let y1 = (y + pm.height() as i32).min(self.height as i32);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        self.upload_rect(
            &self.ink,
            pm.data(),
            pm.width() as usize,
            (x0 - x) as usize,
            (y0 - y) as usize,
            x0 as usize,
            y0 as usize,
            (x1 - x0) as usize,
            (y1 - y0) as usize,
        );
        self.dirty = true;
    }

    /// Upload only the changed part of the ink canvas. Coordinates are physical.
    pub fn present_ink(&mut self, canvas: &Pixmap, x: i32, y: i32, w: i32, h: i32) {
        if self.failed || self.error.load(Ordering::Relaxed) {
            self.failed |= self.error.load(Ordering::Relaxed);
            return;
        }
        let cw = canvas.width() as i32;
        let ch = canvas.height() as i32;
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.width as i32).min(cw);
        let y1 = (y + h).min(self.height as i32).min(ch);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let started = std::time::Instant::now();
        self.upload_rect(
            &self.ink,
            canvas.data(),
            canvas.width() as usize,
            (x0 - x) as usize,
            (y0 - y) as usize,
            x0 as usize,
            y0 as usize,
            (x1 - x0) as usize,
            (y1 - y0) as usize,
        );
        self.dirty = true;
        if perf_enabled() {
            log::info!("[PERF] ink upload {}x{} {:.2}ms", x1 - x0, y1 - y0, started.elapsed().as_secs_f64() * 1000.0);
        }
    }

    /// Upload a tiny-skia UI damage region. Coordinates are physical pixels.
    pub fn present_ui(&mut self, pm: &Pixmap, x: i32, y: i32) {
        if self.failed || self.error.load(Ordering::Relaxed) || pm.width() == 0 || pm.height() == 0 {
            self.failed |= self.error.load(Ordering::Relaxed);
            return;
        }
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + pm.width() as i32).min(self.width as i32);
        let y1 = (y + pm.height() as i32).min(self.height as i32);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let started = std::time::Instant::now();
        self.upload_rect(
            &self.ui,
            pm.data(),
            pm.width() as usize,
            (x0 - x) as usize,
            (y0 - y) as usize,
            x0 as usize,
            y0 as usize,
            (x1 - x0) as usize,
            (y1 - y0) as usize,
        );
        self.dirty = true;
        if perf_enabled() {
            log::info!("[PERF] ui upload {}x{} {:.2}ms", x1 - x0, y1 - y0, started.elapsed().as_secs_f64() * 1000.0);
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) -> bool {
        if width == 0 || height == 0 {
            return false;
        }
        if width == self.width && height == self.height {
            return true;
        }
        let caps = self.surface.get_capabilities(&self.adapter);
        let Some(format) = choose_format(&caps) else { return false };
        let Some(alpha) = choose_alpha(&caps) else { return false };
        self.config.format = format;
        self.config.alpha_mode = alpha;
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.width = width;
        self.height = height;
        self.rebuild_canvas();
        self.dirty = true;
        true
    }

    fn rebuild_canvas(&mut self) {
        let (ink, ink_view) = layer_texture(&self.device, self.width, self.height, "sidera-ink");
        let (ui, ui_view) = layer_texture(&self.device, self.width, self.height, "sidera-ui");
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sidera-layer-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let make_bind = |label: &str, view: &wgpu::TextureView| {
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &self.quad_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
                ],
            })
        };
        self.ink_bind = make_bind("sidera-ink-bind", &ink_view);
        self.ui_bind = make_bind("sidera-ui-bind", &ui_view);
        self.ink = ink;
        self.ink_view = ink_view;
        self.ui = ui;
        self.ui_view = ui_view;
    }


    /// Submit one frame. Returns false when the surface is no longer usable.
    pub fn flush(&mut self) -> bool {
        if self.error.load(Ordering::Relaxed) {
            self.failed = true;
        }
        if self.failed {
            return false;
        }
        if !self.dirty {
            return true;
        }
        self.dirty = false;
        let acquire_started = std::time::Instant::now();
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                self.dirty = true;
                return true;
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                self.dirty = true;
                return true;
            }
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Validation => {
                log::warn!("[GPU] surface lost/validation");
                self.failed = true;
                return false;
            }
        };
        let acquire_ms = acquire_started.elapsed().as_secs_f64() * 1000.0;
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("sidera-gpu-frame"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sidera-gpu-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if self.board_on {
                pass.set_pipeline(&self.board_pipeline);
                pass.set_bind_group(0, &self.board_bind, &[]);
                pass.draw(0..3, 0..1);
            }
            pass.set_pipeline(&self.quad_pipeline);
            pass.set_bind_group(0, &self.ink_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        let submit_started = std::time::Instant::now();
        self.queue.submit(Some(encoder.finish()));
        self.queue.present(frame);
        if perf_enabled() {
            log::info!("[PERF] acquire {:.2}ms present {:.2}ms", acquire_ms, submit_started.elapsed().as_secs_f64() * 1000.0);
        }
        true
    }
}

fn choose_format(caps: &wgpu::SurfaceCapabilities) -> Option<wgpu::TextureFormat> {
    caps.formats
        .iter()
        .copied()
        .find(|format| !format.is_srgb())
        .or_else(|| caps.formats.first().copied())
}

fn choose_alpha(caps: &wgpu::SurfaceCapabilities) -> Option<wgpu::CompositeAlphaMode> {
    use wgpu::CompositeAlphaMode::*;
    if caps.alpha_modes.contains(&PreMultiplied) {
        Some(PreMultiplied)
    } else if caps.alpha_modes.contains(&PostMultiplied) {
        Some(PostMultiplied)
    } else {
        None
    }
}

fn layer_texture(device: &wgpu::Device, width: u32, height: u32, label: &str) -> (wgpu::Texture, wgpu::TextureView) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

fn build_presenter(
    instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    order: &[BackendChoice],
    probe: &[(u8, wgpu::Backends)],
    width: u32,
    height: u32,
    reason: &str,
) -> Result<Presenter, String> {
    let mut bits = 0u8;
    for &(bit, backend) in probe {
        let adapters = futures_lite::future::block_on(instance.enumerate_adapters(backend));
        if adapters.iter().any(|adapter| {
            adapter.get_info().device_type != wgpu::DeviceType::Cpu
                && adapter.is_surface_supported(&surface)
        }) {
            bits |= bit;
        }
    }
    for choice in order {
        let mut choice_reason = String::from("没有适配器");
        let adapters = futures_lite::future::block_on(instance.enumerate_adapters(choice.backend));
        for adapter in adapters {
            let info = adapter.get_info();
            if info.device_type == wgpu::DeviceType::Cpu {
                choice_reason = format!("只有软件适配器 {}", info.name);
                continue;
            }
            if !adapter.is_surface_supported(&surface) {
                choice_reason = format!("适配器 {} 不支持当前窗口 surface", info.name);
                continue;
            }
            let limits = adapter.limits();
            let device_desc = wgpu::DeviceDescriptor {
                label: Some("sidera-gpu"),
                required_features: wgpu::Features::empty(),
                required_limits: limits,
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                memory_hints: wgpu::MemoryHints::default(),
                trace: wgpu::Trace::Off,
            };
            let (device, queue) = match futures_lite::future::block_on(adapter.request_device(&device_desc)) {
                Ok(pair) => pair,
                Err(error) => {
                    choice_reason = format!("创建设备失败：{error}");
                    continue;
                }
            };
            let surface_error = Arc::new(AtomicBool::new(false));
            {
                let surface_error = surface_error.clone();
                device.on_uncaptured_error(Arc::new(move |error| {
                    surface_error.store(true, Ordering::Relaxed);
                    log::warn!("[GPU] {error}");
                }));
            }
            let caps = surface.get_capabilities(&adapter);
            let Some(format) = choose_format(&caps) else {
                choice_reason = "surface 没有可用格式".into();
                continue;
            };
            let Some(alpha_mode) = choose_alpha(&caps) else {
                choice_reason = "surface 不支持透明合成".into();
                continue;
            };
            let Some(mut config) = surface.get_default_config(&adapter, width, height) else {
                choice_reason = "无法生成 surface 配置".into();
                continue;
            };
            config.format = format;
            config.alpha_mode = alpha_mode;
            config.present_mode = wgpu::PresentMode::AutoVsync;
            // One frame in flight is enough for an annotation overlay and keeps
            // the pen from trailing behind the pointer by an extra refresh.
            config.desired_maximum_frame_latency = 1;
            config.width = width;
            config.height = height;
            surface.configure(&device, &config);
            if surface_error.load(Ordering::Relaxed) {
                choice_reason = "surface 配置失败".into();
                continue;
            }

            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("sidera-gpu-shader"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            });
            let board_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("sidera-board-layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });
            let quad_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("sidera-quad-layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                        count: None,
                    },
                ],
            });
            let board_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sidera-board"),
                size: 32 * 4,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let board_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sidera-board"),
                layout: &board_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: board_buffer.as_entire_binding(),
                }],
            });

            let board_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("sidera-board-pipeline"),
                layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("sidera-board-pipeline-layout"),
                    bind_group_layouts: &[Some(&board_layout)],
                    immediate_size: 0,
                })),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_board"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });
            let quad_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("sidera-quad-pipeline"),
                layout: Some(&device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("sidera-quad-pipeline-layout"),
                    bind_group_layouts: &[Some(&quad_layout)],
                    immediate_size: 0,
                })),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_quad"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });

            let (ink, ink_view) = layer_texture(&device, width, height, "sidera-ink");
            let (ui, ui_view) = layer_texture(&device, width, height, "sidera-ui");
            let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("sidera-layer-sampler"),
                address_mode_u: wgpu::AddressMode::ClampToEdge,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Nearest,
                min_filter: wgpu::FilterMode::Nearest,
                ..Default::default()
            });
            let make_bind = |label: &str, view: &wgpu::TextureView| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(label),
                    layout: &quad_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
                    ],
                })
            };
            let ink_bind = make_bind("sidera-ink-bind", &ink_view);
            let ui_bind = make_bind("sidera-ui-bind", &ui_view);
            let info = GpuInfo {
                api: choice.name,
                name: info.name.clone(),
                device_type: format!("{:?}", info.device_type),
            };
            log::info!("[GPU] {}", info.label());
            let mut presenter = Presenter {
                _instance: instance,
                surface,
                device,
                queue,
                adapter,
                config,
                info,
                board_pipeline,
                quad_pipeline,
                board_bind,
                ink_bind,
                ui_bind,
                quad_layout,
                board_buffer,
                ink,
                ink_view,
                ui,
                ui_view,
                width,
                height,
                board_on: false,
                last_board: None,
                error: surface_error.clone(),
                dirty: true,
                failed: false,
                #[cfg(unix)]
                _xcb: None,
            };
            presenter.rebuild_canvas();
            AVAILABLE_BACKENDS.store(bits, Ordering::Relaxed);
            return Ok(presenter);
        }
        log::info!("[GPU] {} 不可用：{}", choice.name, choice_reason);
    }
    Err(reason.to_string())
}

#[cfg(unix)]
fn create_presenter(
    display: RawDisplayHandle,
    window: RawWindowHandle,
    width: u32,
    height: u32,
    preference: crate::app::RenderBackend,
) -> Result<Presenter, String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN | wgpu::Backends::GL,
        flags: wgpu::InstanceFlags::default(),
        memory_budget_thresholds: Default::default(),
        backend_options: Default::default(),
        display: Some(Box::new(DisplaySource(display))),
    });
    let surface = unsafe {
        instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(display),
            raw_window_handle: window,
        })
    }
    .map_err(|error| format!("创建 GPU surface 失败：{error}"))?;
    let order = preference.order().map(|backend| BackendChoice {
        name: if backend == wgpu::Backends::GL { "OpenGL" } else { "Vulkan" },
        backend,
    });
    build_presenter(
        instance,
        surface,
        &order,
        &[(BACKEND_GL, wgpu::Backends::GL), (BACKEND_VULKAN, wgpu::Backends::VULKAN)],
        width,
        height,
        "没有可用的 Vulkan/GL 适配器",
    )
}

/// Create a transparent DirectComposition-backed wgpu surface for a Win32 HWND.
///
/// DXGI swapchains made directly from an HWND are always opaque. The overlay
/// therefore uses wgpu's DirectComposition visual path, which accepts a
/// premultiplied-alpha swapchain and composites it with the desktop.
#[cfg(windows)]
pub fn windows_presenter(hwnd: isize, width: u32, height: u32) -> Result<Presenter, String> {
    let hwnd = std::num::NonZeroIsize::new(hwnd).ok_or("无效的 Windows 窗口")?;
    let window_handle = RawWindowHandle::Win32(
        raw_window_handle::Win32WindowHandle::new(hwnd),
    );
    let display_handle = RawDisplayHandle::Windows(
        raw_window_handle::WindowsDisplayHandle::new(),
    );
    let mut backend_options = wgpu::BackendOptions::from_env_or_default();
    backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::DX12,
        flags: wgpu::InstanceFlags::default(),
        memory_budget_thresholds: Default::default(),
        backend_options,
        display: None,
    });
    let surface = unsafe {
        instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(display_handle),
            raw_window_handle: window_handle,
        })
    }
    .map_err(|error| format!("创建 D3D12 surface 失败：{error}"))?;
    build_presenter(
        instance,
        surface,
        &[BackendChoice { name: "D3D12", backend: wgpu::Backends::DX12 }],
        &[],
        width,
        height,
        "没有可用的 D3D12 适配器",
    )
}

#[cfg(unix)]
pub fn x11_presenter(window: u32, width: u32, height: u32, preference: crate::app::RenderBackend) -> Result<Presenter, String> {
    let xcb = XcbConnection::open().ok_or_else(|| "无法打开 libxcb 连接".to_string())?;
    let display = xcb.display_handle().ok_or_else(|| "无法读取 XCB 连接指针".to_string())?;
    let window_handle = RawWindowHandle::Xcb(raw_window_handle::XcbWindowHandle::new(
        NonZeroU32::new(window).ok_or("无效的 X11 窗口")?,
    ));
    let mut presenter = create_presenter(display, window_handle, width, height, preference)?;
    presenter._xcb = Some(xcb);
    Ok(presenter)
}

#[cfg(unix)]
pub fn wayland_presenter(
    display_ptr: *mut c_void,
    surface_ptr: *mut c_void,
    width: u32,
    height: u32,
    preference: crate::app::RenderBackend,
) -> Result<Presenter, String> {
    let display = NonNull::new(display_ptr).ok_or("无效的 Wayland display")?;
    let surface = NonNull::new(surface_ptr).ok_or("无效的 Wayland surface")?;
    let display_handle = RawDisplayHandle::Wayland(raw_window_handle::WaylandDisplayHandle::new(display));
    let window_handle = RawWindowHandle::Wayland(raw_window_handle::WaylandWindowHandle::new(surface));
    create_presenter(display_handle, window_handle, width, height, preference)
}

/// Returns true when the render preference stored by the settings UI wants the
/// GPU path. Environment overrides are intended for field diagnostics.
pub fn requested() -> bool {
    match std::env::var("SIDERA_RENDER")
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "cpu" => return false,
        "gpu" | "vulkan" | "gl" | "opengl" | "dx12" | "d3d12" => return true,
        _ => (),
    }
    !crate::app::load_render_compat()
}

pub fn preferred_backend() -> crate::app::RenderBackend {
    match std::env::var("SIDERA_RENDER")
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "gl" | "opengl" | "gles" => crate::app::RenderBackend::OpenGl,
        "vulkan" | "vk" => crate::app::RenderBackend::Vulkan,
        _ => crate::app::load_render_backend(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(whiteboard: bool) -> crate::app::App {
        let mut app = crate::app::App::new(Pixmap::new(32, 32).unwrap(), 64, 48);
        app.whiteboard = whiteboard;
        app
    }

    #[test]
    fn board_uniforms_are_only_built_for_the_whiteboard() {
        assert!(BoardUniforms::from_app(&app(false)).is_none());
        let board = BoardUniforms::from_app(&app(true)).expect("whiteboard board");
        // Default whiteboard background is the white board.
        assert_eq!(&board.data[8..11], &[1.0, 1.0, 1.0]);
        assert_eq!(board.data[24], 0.0); // no conic
    }

    #[test]
    fn conic_kind_and_direction_reach_the_shader() {
        let mut app = app(true);
        app.coord = Some(crate::app::CoordGuide::new(
            64,
            48,
            crate::app::ConicKind::Parabola,
            crate::app::ConicDirection::Down,
        ));
        let board = BoardUniforms::from_app(&app).unwrap();
        assert_eq!(board.data[24], 3.0);
        assert_eq!(board.data[27], 2.0);
    }
}
