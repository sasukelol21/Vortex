use iced::mouse;
use iced::widget::shader::{self, wgpu, Primitive, Program, Storage, Viewport};
use iced::{Color, Rectangle};

use crate::theme::{Palette, ThemeMode};

/// Silky GPU WGSL aurora/nebula backdrop shader with smooth cover-color tinting (zero banding/blocks)
#[derive(Debug, Clone)]
pub struct AuroraShader {
    pub palette: Palette,
    pub mode: ThemeMode,
    pub time: f32,
    pub cover_tint: Color,
    pub bass_pulse: f32,
}

impl<Message> Program<Message> for AuroraShader {
    type State = ();
    type Primitive = AuroraPrimitive;

    fn draw(
        &self,
        _state: &Self::State,
        _cursor: mouse::Cursor,
        bounds: Rectangle,
    ) -> Self::Primitive {
        let p = self.palette;
        let dark = if self.mode == ThemeMode::Dark { 1.0 } else { 0.0 };
        let ct = self.cover_tint;
        AuroraPrimitive {
            uniforms: [
                bounds.width.max(1.0),
                bounds.height.max(1.0),
                self.time,
                dark,
                p.deep.r,
                p.deep.g,
                p.deep.b,
                self.bass_pulse.clamp(0.0, 1.0),
                p.field.r,
                p.field.g,
                p.field.b,
                1.0,
                p.accent.r,
                p.accent.g,
                p.accent.b,
                1.0,
                ct.r,
                ct.g,
                ct.b,
                ct.a,
            ],
        }
    }
}

#[derive(Debug)]
pub struct AuroraPrimitive {
    uniforms: [f32; 20],
}

struct AuroraPipeline {
    pipeline: wgpu::RenderPipeline,
    uniform_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

const WGSL_SRC: &str = r#"
struct Uniforms {
    res_time_dark: vec4<f32>,
    col_deep: vec4<f32>,
    col_field: vec4<f32>,
    col_accent: vec4<f32>,
    col_cover: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let pos = positions[vi];
    var out: VsOut;
    out.pos = vec4<f32>(pos, 0.0, 1.0);
    // uv.y = 1.0 at top of window, 0.0 at bottom
    out.uv = vec2<f32>(pos.x * 0.5 + 0.5, pos.y * 0.5 + 0.5);
    return out;
}

fn srgb_to_lin(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn hash21(p_in: vec2<f32>) -> f32 {
    let q = p_in * vec2<f32>(123.34, 456.21);
    var p = q - floor(q);
    p = p + vec2<f32>(dot(p, p + vec2<f32>(45.32)));
    let prod = p.x * p.y;
    return prod - floor(prod);
}

// Pure C-infinity analytic smooth wave field (zero grid cells, zero floor/fract -> ZERO squares or lines!)
fn fbm(p_in: vec2<f32>) -> f32 {
    var p = p_in * 1.35;
    var sum = 0.0;
    var amp = 0.50;
    let rot = mat2x2<f32>(0.80, -0.60, 0.60, 0.80);
    for (var i = 0; i < 4; i = i + 1) {
        let w = sin(p.x + cos(p.y * 1.15 + 0.7)) * cos(p.y - sin(p.x * 0.92 - 0.4));
        sum = sum + amp * (0.5 + 0.5 * w);
        p = (rot * p) * 1.85 + vec2<f32>(1.73, 2.91);
        amp = amp * 0.50;
    }
    return sum;
}

struct RibbonRes {
    val: f32,
    d: f32,
    warp: vec2<f32>,
};

fn ribbon(p: vec2<f32>, t: f32, seed: f32, base_y: f32, tilt: f32, dark: f32) -> RibbonRes {
    let warp = vec2<f32>(
        fbm(p * 0.80 + vec2<f32>(t, seed)),
        fbm(p * 0.80 + vec2<f32>(seed, -t)),
    );
    let q = p + (warp - vec2<f32>(0.5)) * 0.54;
    let path = base_y + tilt * q.x + 0.17 * sin(q.x * 1.45 + seed + t * 1.9) + 0.075 * sin(q.x * 3.4 - t * 1.3 + seed * 2.0);
    let d = q.y - path;
    var body = 0.0;
    if (d > 0.0) {
        body = exp(-d * mix(6.8, 4.6, dark));
    } else {
        body = exp(-d * d * mix(340.0, 440.0, dark));
    }
    let rays = 0.48 + 0.52 * fbm(vec2<f32>(q.x * 15.0 + warp.x * 4.5, seed + t * 0.55));
    let along = smoothstep(0.20, 0.72, fbm(vec2<f32>(q.x * 1.0 - t * 1.2, seed * 3.1)));
    let val = body * mix(1.0, rays, smoothstep(0.0, 0.06, d)) * along;
    return RibbonRes(val, d, warp);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let res = u.res_time_dark.xy;
    let time = u.res_time_dark.z;
    let dark = u.res_time_dark.w;
    let uv = in.uv;
    let aspect = res.x / max(res.y, 1.0);
    let p = vec2<f32>((uv.x - 0.5) * aspect, uv.y);
    let t = time * 0.11;

    let deep = srgb_to_lin(u.col_deep.rgb);
    let bass = clamp(u.col_deep.w, 0.0, 1.0);
    let field = srgb_to_lin(u.col_field.rgb);
    let accent = srgb_to_lin(u.col_accent.rgb);
    let cover_lin = srgb_to_lin(u.col_cover.rgb);
    let cover_mix = clamp(u.col_cover.a, 0.0, 1.0);

    // Rich velvety dark base with subtle vertical depth gradient
    var base_col = mix(deep * 0.50, field * 0.68, smoothstep(0.0, 0.85, uv.y));
    if (dark < 0.5) {
        base_col = mix(field, deep, smoothstep(0.0, 1.0, 1.0 - uv.y));
    }

    // Harmonic silk tones blending theme accent with active album cover tint
    let main_tint = mix(accent, cover_lin, cover_mix * 0.55);
    let tone_a = mix(main_tint, vec3<f32>(0.82, 0.76, 0.96), 0.25);
    let tone_b = mix(accent, cover_lin, cover_mix * 0.35);
    let tone_c = mix(field, main_tint, 0.55);

    var sky = vec3<f32>(0.0);

    let r1 = ribbon(p, t, 0.0, 0.67, 0.15, dark);
    let c1 = mix(tone_b, tone_a, smoothstep(-0.04, 0.25, r1.d));
    sky = sky + c1 * r1.val * 0.95;

    let r2 = ribbon(p, t * 0.8, 4.1, 0.80, -0.19, dark);
    let c2 = mix(tone_a, tone_c, smoothstep(0.0, 0.22, r2.d));
    sky = sky + c2 * (r2.val * 0.72);

    let r3 = ribbon(p, t * 1.15, 9.7, 0.51, 0.06, dark);
    sky = sky + mix(tone_c, tone_a, 0.5) * (r3.val * 0.44);

    // Soft central halo right behind the Discover carousel (pulses gently with bass!)
    let pool = exp(-length((p - vec2<f32>(0.0, 0.68)) * vec2<f32>(0.9, 1.8)) * 2.4) * (0.30 + bass * 0.28);
    sky = sky + tone_a * pool;

    // Smooth atmospheric mist clouds (WGSL strict low < high smoothstep!)
    let high_mist = smoothstep(0.38, 0.82, fbm(p * vec2<f32>(1.05, 2.3) + vec2<f32>(t * 1.1, 1.3))) * smoothstep(0.35, 1.0, uv.y);
    let low_band = (1.0 - smoothstep(0.28, 0.60, uv.y)) * smoothstep(0.04, 0.34, uv.y);
    let low_mist = smoothstep(0.38, 0.80, fbm(p * vec2<f32>(1.3, 3.6) + vec2<f32>(-t * 2.1, 7.7))) * low_band;
    let mist = high_mist * 0.65 + low_mist * 0.75;

    // Soft glowing bokeh stardust motes (strict low < high smoothstep -> ZERO square blocks!)
    let cell = p * 7.0 + vec2<f32>(0.0, t * 4.2);
    let cid = floor(cell);
    let seed = hash21(cid);
    var mote = 0.0;
    if (seed > 0.82) {
        let jitter = (vec2<f32>(hash21(cid + vec2<f32>(3.0, 1.0)), hash21(cid + vec2<f32>(9.0, 5.0))) - vec2<f32>(0.5)) * 0.56;
        let dist = length(fract(cell) - vec2<f32>(0.5) - jitter);
        mote = 1.0 - smoothstep(0.0, 0.09, dist);
        mote = mote * mote * smoothstep(0.20, 0.56, uv.y) * (0.45 + 0.55 * sin(time * 0.9 + seed * 40.0));
    }

    // Soft wavy bottom fade so lower content remains crisp and deep
    let edge = 0.14 + 0.025 * sin(p.x * 2.1 + t * 4.5) + 0.012 * sin(p.x * 5.3 - t * 3.5);
    let fade = smoothstep(edge - 0.12, edge + 0.16, uv.y);

    let aurora_strength = select(0.22, 0.44, dark > 0.5) * (1.0 + bass * 0.48);
    let mist_strength = select(0.09, 0.17, dark > 0.5) * (1.0 + bass * 0.32);

    var out_col = base_col;
    out_col = out_col + sky * fade * aurora_strength;
    out_col = out_col + mix(tone_c, tone_a, 0.35) * mist * fade * mist_strength;
    out_col = out_col + mix(tone_a, vec3<f32>(1.0), 0.75) * mote * fade * select(0.20, 0.52, dark > 0.5);

    // Subtle filmic corner vignette in dark mode
    if (dark > 0.5) {
        let d_ctr = uv - vec2<f32>(0.5, 0.54);
        let vig = 1.0 - 0.32 * dot(d_ctr, d_ctr);
        out_col = out_col * clamp(vig, 0.62, 1.0);
    }

    return vec4<f32>(clamp(out_col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
"#;

impl Primitive for AuroraPrimitive {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        storage: &mut Storage,
        _bounds: &Rectangle,
        _viewport: &Viewport,
    ) {
        if !storage.has::<AuroraPipeline>() {
            let shader_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("vortex.aurora.shader"),
                source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(WGSL_SRC)),
            });

            let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("vortex.aurora.uniforms"),
                size: (20 * std::mem::size_of::<f32>()) as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });

            let bind_group_layout =
                device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("vortex.aurora.bgl"),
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

            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("vortex.aurora.bg"),
                layout: &bind_group_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buf.as_entire_binding(),
                }],
            });

            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("vortex.aurora.layout"),
                bind_group_layouts: &[&bind_group_layout],
                push_constant_ranges: &[],
            });

            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("vortex.aurora.pipeline"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader_mod,
                    entry_point: "vs_main",
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader_mod,
                    entry_point: "fs_main",
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
            });

            storage.store(AuroraPipeline {
                pipeline,
                uniform_buf,
                bind_group,
            });
        }

        if let Some(pipe) = storage.get::<AuroraPipeline>() {
            let mut raw = [0u8; 80];
            for (i, &val) in self.uniforms.iter().enumerate() {
                raw[i * 4..(i + 1) * 4].copy_from_slice(&val.to_ne_bytes());
            }
            queue.write_buffer(&pipe.uniform_buf, 0, &raw);
        }
    }

    fn render(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        storage: &Storage,
        target: &wgpu::TextureView,
        clip_bounds: &Rectangle<u32>,
    ) {
        let Some(pipe) = storage.get::<AuroraPipeline>() else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("vortex.aurora.pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_scissor_rect(
            clip_bounds.x,
            clip_bounds.y,
            clip_bounds.width,
            clip_bounds.height,
        );
        pass.set_pipeline(&pipe.pipeline);
        pass.set_bind_group(0, &pipe.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

pub fn aurora_backdrop<'a, Message: 'a>(
    palette: Palette,
    mode: ThemeMode,
    time: f32,
    cover_tint: Color,
    bass_pulse: f32,
) -> iced::Element<'a, Message> {
    shader::Shader::new(AuroraShader {
        palette,
        mode,
        time,
        cover_tint,
        bass_pulse,
    })
    .width(iced::Length::Fill)
    .height(iced::Length::Fill)
    .into()
}
