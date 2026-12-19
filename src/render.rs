// GPU resources: pipelines, render targets, uniform layouts.
use crate::shaders;
use miniquad::*;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct BlockU {
    pub mvp: [f32; 16],
    pub light_vp: [f32; 16],
    pub cam: [f32; 4],
    pub sun: [f32; 4],
    pub ldir: [f32; 4],
    pub lcol: [f32; 4],
    pub fogc: [f32; 4],
    pub misc: [f32; 4],
    pub hand: [f32; 4],
    pub handc: [f32; 4],
    /// drawing centre: subtracted from every position (see `Stage::render_origin`)
    pub org: [f32; 4],
}
#[repr(C)]
pub struct ShadowU {
    pub light_vp: [f32; 16],
    pub cam: [f32; 4],
    pub org: [f32; 4],
}
#[repr(C)]
pub struct WaterU {
    pub mvp: [f32; 16],
    pub cam: [f32; 4],
    pub sun: [f32; 4],
    pub fogc: [f32; 4],
    pub misc: [f32; 4],
    pub skyz: [f32; 4],
    pub lcol: [f32; 4],
    pub org: [f32; 4],
}
#[repr(C)]
pub struct SkyU {
    pub inv_vp: [f32; 16],
    pub cam: [f32; 4],
    pub sun: [f32; 4],
    pub hor: [f32; 4],
    pub zen: [f32; 4],
}
#[repr(C)]
pub struct ColorU {
    pub mvp: [f32; 16],
    pub org: [f32; 4],
}
#[repr(C)]
pub struct UiU {
    pub screen: [f32; 4],
}
#[repr(C)]
pub struct PostU {
    pub params: [f32; 4],
}
#[repr(C)]
pub struct CompU {
    pub params: [f32; 4],
    pub params2: [f32; 4],
    pub tint: [f32; 4],
}

pub struct Pipes {
    pub block: Pipeline,
    pub held: Pipeline,
    pub shadow: Pipeline,
    pub water: Pipeline,
    pub sky: Pipeline,
    pub part: Pipeline,
    pub glow: Pipeline,
    pub line: Pipeline,
    pub ui: Pipeline,
    pub bright: Pipeline,
    pub blur: Pipeline,
    pub rays: Pipeline,
    pub comp: Pipeline,
}

fn mk(ctx: &mut dyn RenderingBackend, vs: &str, fs: &str, images: &[&str], uniforms: &[(&str, UniformType)]) -> ShaderId {
    let meta = ShaderMeta {
        images: images.iter().map(|s| s.to_string()).collect(),
        uniforms: UniformBlockLayout { uniforms: uniforms.iter().map(|(n, t)| UniformDesc::new(n, *t)).collect() },
    };
    match ctx.new_shader(ShaderSource::Glsl { vertex: vs, fragment: fs }, meta) {
        Ok(s) => s,
        Err(e) => panic!("shader error: {:?}", e),
    }
}

impl Pipes {
    pub fn new(ctx: &mut dyn RenderingBackend) -> Pipes {
        use UniformType::*;
        let block_sh = mk(
            ctx,
            shaders::BLOCK_VS,
            shaders::BLOCK_FS,
            &["tex", "avgtex", "shadowmap"],
            &[("mvp", Mat4), ("light_vp", Mat4), ("cam", Float4), ("sun", Float4), ("ldir", Float4), ("lcol", Float4), ("fogc", Float4), ("misc", Float4), ("hand", Float4), ("handc", Float4), ("org", Float4)],
        );
        let shadow_sh = mk(ctx, shaders::SHADOW_VS, shaders::SHADOW_FS, &["tex"], &[("light_vp", Mat4), ("cam", Float4), ("org", Float4)]);
        let water_sh = mk(
            ctx,
            shaders::WATER_VS,
            shaders::WATER_FS,
            &[],
            &[("mvp", Mat4), ("cam", Float4), ("sun", Float4), ("fogc", Float4), ("misc", Float4), ("skyz", Float4), ("lcol", Float4), ("org", Float4)],
        );
        let sky_sh = mk(ctx, shaders::SKY_VS, shaders::SKY_FS, &[], &[("inv_vp", Mat4), ("cam", Float4), ("sun", Float4), ("hor", Float4), ("zen", Float4)]);
        let color_sh = mk(ctx, shaders::COLOR_VS, shaders::COLOR_FS, &[], &[("mvp", Mat4), ("org", Float4)]);
        let ui_sh = mk(ctx, shaders::UI_VS, shaders::UI_FS, &["tex"], &[("screen", Float4)]);
        let bright_sh = mk(ctx, shaders::POST_VS, shaders::BRIGHT_FS, &["src"], &[("params", Float4)]);
        let blur_sh = mk(ctx, shaders::POST_VS, shaders::BLUR_FS, &["src"], &[("params", Float4)]);
        let rays_sh = mk(ctx, shaders::POST_VS, shaders::RAYS_FS, &["src"], &[("params", Float4)]);
        let comp_sh = mk(ctx, shaders::POST_VS, shaders::COMPOSITE_FS, &["scene", "bloom", "rays"], &[("params", Float4), ("params2", Float4), ("tint", Float4)]);

        let block_layout = [BufferLayout { stride: 48, ..Default::default() }];
        let block_attrs = [
            VertexAttribute::new("in_pos", VertexFormat::Float3),
            VertexAttribute::new("in_uv", VertexFormat::Float2),
            VertexAttribute::new("in_l0", VertexFormat::Float4),
            VertexAttribute::new("in_l1", VertexFormat::Float3),
        ];
        let alpha = Some(BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), BlendFactor::OneMinusValue(BlendValue::SourceAlpha)));
        let keep_a = Some(BlendState::new(Equation::Add, BlendFactor::Zero, BlendFactor::One));
        let add_a = Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::One));

        let block = ctx.new_pipeline(&block_layout, &block_attrs, block_sh, PipelineParams { depth_test: Comparison::LessOrEqual, depth_write: true, cull_face: CullFace::Back, ..Default::default() });
        let held = ctx.new_pipeline(&block_layout, &block_attrs, block_sh, PipelineParams { depth_test: Comparison::LessOrEqual, depth_write: true, cull_face: CullFace::Back, ..Default::default() });
        let shadow = ctx.new_pipeline(&block_layout, &block_attrs, shadow_sh, PipelineParams { depth_test: Comparison::LessOrEqual, depth_write: true, cull_face: CullFace::Nothing, ..Default::default() });
        let water = ctx.new_pipeline(
            &block_layout,
            &block_attrs,
            water_sh,
            PipelineParams { depth_test: Comparison::LessOrEqual, depth_write: true, cull_face: CullFace::Nothing, color_blend: alpha, alpha_blend: add_a, ..Default::default() },
        );
        let sky = ctx.new_pipeline(&[BufferLayout::default()], &[VertexAttribute::new("in_pos", VertexFormat::Float2)], sky_sh, PipelineParams { depth_test: Comparison::Always, depth_write: false, ..Default::default() });
        let color_layout = [BufferLayout { stride: 36, ..Default::default() }];
        let color_attrs = [VertexAttribute::new("in_pos", VertexFormat::Float3), VertexAttribute::new("in_col", VertexFormat::Float4), VertexAttribute::new("in_uv", VertexFormat::Float2)];
        let part = ctx.new_pipeline(&color_layout, &color_attrs, color_sh, PipelineParams { depth_test: Comparison::LessOrEqual, depth_write: true, color_blend: alpha, alpha_blend: keep_a, ..Default::default() });
        let glow = ctx.new_pipeline(
            &color_layout,
            &color_attrs,
            color_sh,
            PipelineParams {
                depth_test: Comparison::LessOrEqual,
                depth_write: true,
                color_blend: Some(BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), BlendFactor::One)),
                alpha_blend: keep_a,
                ..Default::default()
            },
        );
        let line = ctx.new_pipeline(
            &color_layout,
            &color_attrs,
            color_sh,
            PipelineParams { depth_test: Comparison::LessOrEqual, depth_write: true, color_blend: alpha, alpha_blend: keep_a, primitive_type: PrimitiveType::Lines, ..Default::default() },
        );
        let ui = ctx.new_pipeline(
            &[BufferLayout { stride: 32, ..Default::default() }],
            &[VertexAttribute::new("in_pos", VertexFormat::Float2), VertexAttribute::new("in_uv", VertexFormat::Float2), VertexAttribute::new("in_col", VertexFormat::Float4)],
            ui_sh,
            PipelineParams { depth_test: Comparison::Always, depth_write: false, color_blend: alpha, alpha_blend: keep_a, ..Default::default() },
        );
        let post = |ctx: &mut dyn RenderingBackend, sh| {
            ctx.new_pipeline(&[BufferLayout::default()], &[VertexAttribute::new("in_pos", VertexFormat::Float2)], sh, PipelineParams { depth_test: Comparison::Always, depth_write: false, ..Default::default() })
        };
        let bright = post(ctx, bright_sh);
        let blur = post(ctx, blur_sh);
        let rays = post(ctx, rays_sh);
        let comp = post(ctx, comp_sh);
        Pipes { block, held, shadow, water, sky, part, glow, line, ui, bright, blur, rays, comp }
    }
}

fn rt(ctx: &mut dyn RenderingBackend, w: u32, h: u32, fmt: TextureFormat, filter: FilterMode) -> TextureId {
    ctx.new_render_texture(TextureParams {
        width: w.max(1),
        height: h.max(1),
        format: fmt,
        min_filter: filter,
        mag_filter: filter,
        wrap: TextureWrap::Clamp,
        ..Default::default()
    })
}

pub struct Targets {
    pub w: u32,
    pub h: u32,
    pub scene: TextureId,
    pub scene_depth: TextureId,
    pub scene_pass: RenderPass,
    pub bright: TextureId,
    pub bright_pass: RenderPass,
    pub blur: TextureId,
    pub blur_pass: RenderPass,
    pub rays: TextureId,
    pub rays_pass: RenderPass,
}

impl Targets {
    pub fn new(ctx: &mut dyn RenderingBackend, w: u32, h: u32) -> Targets {
        let scene = rt(ctx, w, h, TextureFormat::RGBA16F, FilterMode::Linear);
        let scene_depth = rt(ctx, w, h, TextureFormat::Depth32, FilterMode::Nearest);
        let scene_pass = ctx.new_render_pass(scene, Some(scene_depth));
        let (qw, qh) = ((w / 4).max(1), (h / 4).max(1));
        let bright = rt(ctx, qw, qh, TextureFormat::RGBA16F, FilterMode::Linear);
        let bright_pass = ctx.new_render_pass(bright, None);
        let blur = rt(ctx, qw, qh, TextureFormat::RGBA16F, FilterMode::Linear);
        let blur_pass = ctx.new_render_pass(blur, None);
        let rays = rt(ctx, qw, qh, TextureFormat::RGBA16F, FilterMode::Linear);
        let rays_pass = ctx.new_render_pass(rays, None);
        Targets { w, h, scene, scene_depth, scene_pass, bright, bright_pass, blur, blur_pass, rays, rays_pass }
    }

    pub fn delete(self, ctx: &mut dyn RenderingBackend) {
        for p in [self.scene_pass, self.bright_pass, self.blur_pass, self.rays_pass] {
            ctx.delete_render_pass(p);
        }
        for t in [self.scene, self.scene_depth, self.bright, self.blur, self.rays] {
            ctx.delete_texture(t);
        }
    }
}

pub struct ShadowTarget {
    pub size: u32,
    pub tex: TextureId,
    pub depth: TextureId,
    pub pass: RenderPass,
}

impl ShadowTarget {
    pub fn new(ctx: &mut dyn RenderingBackend, size: u32) -> ShadowTarget {
        let tex = rt(ctx, size, size, TextureFormat::RGBA8, FilterMode::Nearest);
        let depth = rt(ctx, size, size, TextureFormat::Depth32, FilterMode::Nearest);
        let pass = ctx.new_render_pass(tex, Some(depth));
        ShadowTarget { size, tex, depth, pass }
    }
    pub fn delete(self, ctx: &mut dyn RenderingBackend) {
        ctx.delete_render_pass(self.pass);
        ctx.delete_texture(self.tex);
        ctx.delete_texture(self.depth);
    }
}
