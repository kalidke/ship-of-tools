//! The nav spill's backing strip as pixels, through the window's own overlay pass on a native `State`: the strip hides
//! whatever the pass drew beneath it. A `State` exists only inside a native window; this runs in the window_minimized
//! target's fixtures child (`ui/app/native_children.rs`).

use super::*;

impl State {
    /// The pixels of one overlay pass over a surface cleared to `under`: the strip's middle, its row's cell just left of
    /// it (still `under`), and the same cell of the row above. Nothing else is drawn, so what shows in the strip is the
    /// strip's own paint blended with `under`, which stands for the at-rest row, the divider and the preview.
    fn spill_pass_pixels(&mut self, under: wgpu::Color, seg: &NavSpillSeg) -> Result<([u8; 4], [u8; 4])> {
        let config = self.gpu.config();
        let (width, height, format) = (config.width, config.height, config.format);
        let texture = self.gpu.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("spill-fixture"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.gpu.device().create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("spill-fixture") });
        {
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("spill-fixture"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(under), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
            self.paint_overlays(&mut rpass, None, None, Vec::new())?;
        }
        let (buf, padded, _) = crate::ui::render::stage_capture(self.gpu.device(), &mut encoder, &texture, width, height);
        self.gpu.queue().submit(std::iter::once(encoder.finish()));
        let slice = buf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| { let _ = tx.send(r); });
        self.gpu.device().poll(wgpu::Maintain::Wait);
        rx.recv().context("readback channel closed")?.context("map_async failed")?;
        let data = slice.get_mapped_range();
        let (cw, ch, ox, oy) = (self.canvas.cell_w(), self.canvas.cell_h(), self.canvas.origin_x(), self.canvas.origin_y());
        let at = |x: f32, y: f32| -> Result<[u8; 4]> {
            let (x, y) = (x as u32, y as u32);
            anyhow::ensure!(x < width && y < height, "pixel {x},{y} is off the {width}x{height} surface");
            let i = (y * padded + x * 4) as usize;
            Ok([data[i], data[i + 1], data[i + 2], data[i + 3]])
        };
        let strip_y = oy + seg.row as f32 * ch;
        let middle = at(ox + (seg.x as f32 + (seg.width_cells + 1) as f32 / 2.0) * cw, strip_y + ch / 2.0)?;
        let beside = at(ox + (seg.x as f32 - 1.0) * cw + cw / 2.0, strip_y + ch / 2.0)?;
        drop(data);
        buf.unmap();
        Ok((middle, beside))
    }

    /// A spilled row's backing hides everything beneath it: the strip over a bright red surface and over a white one
    /// reads the same, and is neither of them, where the surface beside the strip still reads as what was drawn.
    #[allow(dead_code, reason = "runs only inside a native State, from the window_minimized fixtures child")]
    pub(in crate::ui) fn a_spilled_rows_backing_hides_what_is_beneath_it(&mut self) -> Result<()> {
        let seg = NavSpillSeg { x: 3, row: 4, text: "a long row of the nav pane".into(), width_cells: 20, color: None, bold: false, dim: false };
        self.nav_spill.publish(vec![seg.clone()]);
        let red = wgpu::Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };
        let white = wgpu::Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
        let (over_red, beside_red) = self.spill_pass_pixels(red, &seg)?;
        let (over_white, beside_white) = self.spill_pass_pixels(white, &seg)?;
        self.nav_spill.clear_segments();
        anyhow::ensure!(beside_red != beside_white, "the pass drew the surface beside the strip the same over red and white");
        anyhow::ensure!(over_red != beside_red && over_white != beside_white, "the strip drew nothing over the surface");
        anyhow::ensure!(over_red == over_white, "the surface shows through the strip: {over_red:?} over red, {over_white:?} over white");
        Ok(())
    }
}
