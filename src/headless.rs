//! Dedicated server: the game without a window. A graphics backend that draws nothing, so the
//! world, the creatures and the multiplayer host run exactly as in the game.

use miniquad::*;

pub struct NullBackend {
    next: usize,
}

impl NullBackend {
    pub fn new() -> NullBackend {
        NullBackend { next: 1 }
    }
    fn id(&mut self) -> usize {
        self.next += 1;
        self.next
    }
}

// miniquad's handles are plain numbers inside; nothing ever looks them up here
fn handle<T>(n: usize) -> T {
    assert_eq!(std::mem::size_of::<T>(), std::mem::size_of::<usize>());
    unsafe { std::mem::transmute_copy::<usize, T>(&n) }
}

impl RenderingBackend for NullBackend {
    fn info(&self) -> ContextInfo {
        panic!("no graphics in server mode")
    }
    fn new_shader(&mut self, _: ShaderSource, _: ShaderMeta) -> Result<ShaderId, ShaderError> {
        let n = self.id();
        Ok(handle(n))
    }
    fn new_texture(&mut self, _: TextureAccess, _: TextureSource, _: TextureParams) -> TextureId {
        let n = self.id();
        TextureId::from_raw_id(RawId::OpenGl(n as u32))
    }
    fn texture_params(&self, _: TextureId) -> TextureParams {
        TextureParams::default()
    }
    unsafe fn texture_raw_id(&self, _: TextureId) -> RawId {
        RawId::OpenGl(0)
    }
    fn texture_set_min_filter(&mut self, _: TextureId, _: FilterMode, _: MipmapFilterMode) {}
    fn texture_set_mag_filter(&mut self, _: TextureId, _: FilterMode) {}
    fn texture_set_wrap(&mut self, _: TextureId, _: TextureWrap, _: TextureWrap) {}
    fn texture_generate_mipmaps(&mut self, _: TextureId) {}
    fn texture_resize(&mut self, _: TextureId, _: u32, _: u32, _: Option<&[u8]>) {}
    fn texture_read_pixels(&mut self, _: TextureId, _: &mut [u8]) {}
    fn texture_update_part(&mut self, _: TextureId, _: i32, _: i32, _: i32, _: i32, _: &[u8]) {}
    fn new_render_pass_mrt(&mut self, _: &[TextureId], _: Option<&[TextureId]>, _: Option<TextureId>) -> RenderPass {
        let n = self.id();
        handle(n)
    }
    fn render_pass_color_attachments(&self, _: RenderPass) -> &[TextureId] {
        &[]
    }
    fn delete_render_pass(&mut self, _: RenderPass) {}
    fn new_pipeline(&mut self, _: &[BufferLayout], _: &[VertexAttribute], _: ShaderId, _: PipelineParams) -> Pipeline {
        let n = self.id();
        handle(n)
    }
    fn apply_pipeline(&mut self, _: &Pipeline) {}
    fn delete_pipeline(&mut self, _: Pipeline) {}
    fn new_buffer(&mut self, _: BufferType, _: BufferUsage, _: BufferSource) -> BufferId {
        let n = self.id();
        handle(n)
    }
    fn buffer_update(&mut self, _: BufferId, _: BufferSource) {}
    fn buffer_size(&mut self, _: BufferId) -> usize {
        0
    }
    fn delete_buffer(&mut self, _: BufferId) {}
    fn delete_texture(&mut self, _: TextureId) {}
    fn delete_shader(&mut self, _: ShaderId) {}
    fn apply_viewport(&mut self, _: i32, _: i32, _: i32, _: i32) {}
    fn apply_scissor_rect(&mut self, _: i32, _: i32, _: i32, _: i32) {}
    fn apply_bindings_from_slice(&mut self, _: &[BufferId], _: BufferId, _: &[TextureId]) {}
    fn apply_uniforms_from_bytes(&mut self, _: *const u8, _: usize) {}
    fn clear(&mut self, _: Option<(f32, f32, f32, f32)>, _: Option<f32>, _: Option<i32>) {}
    fn begin_default_pass(&mut self, _: PassAction) {}
    fn begin_pass(&mut self, _: Option<RenderPass>, _: PassAction) {}
    fn end_render_pass(&mut self) {}
    fn commit_frame(&mut self) {}
    fn draw(&self, _: i32, _: i32, _: i32) {}
}
