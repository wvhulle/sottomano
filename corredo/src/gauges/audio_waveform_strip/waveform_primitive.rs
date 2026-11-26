use std::{
    num::NonZeroU64,
    sync::atomic::{AtomicU32, Ordering},
};

use iced::{
    Color, Rectangle,
    advanced::graphics::color,
    alignment::Vertical,
    wgpu,
    widget::shader::{Pipeline, Primitive, Viewport},
};

use super::WAVEFORM_BANDS;

const UNIFORM_FLOATS: usize = 24;
const UNIFORM_BYTES: u64 = (UNIFORM_FLOATS * size_of::<f32>()) as u64;
const SLOT_CAPACITY: u32 = 64;
const UNPREPARED_SLOT: u32 = u32::MAX;
const SHADER_LABEL: &str = "audio waveform strip";

#[derive(Debug)]
pub(super) struct WaveformPrimitive {
    bands: [f32; WAVEFORM_BANDS],
    color: Color,
    elapsed_seconds: f32,
    anchored_edge: Vertical,
    prepared_slot: AtomicU32,
}

impl WaveformPrimitive {
    pub(super) fn new(
        bands: [f32; WAVEFORM_BANDS],
        color: Color,
        elapsed_seconds: f32,
        anchored_edge: Vertical,
    ) -> Self {
        Self {
            bands,
            color,
            elapsed_seconds,
            anchored_edge,
            prepared_slot: AtomicU32::new(UNPREPARED_SLOT),
        }
    }

    fn uniform_bytes(&self, bounds: &Rectangle, scale_factor: f32) -> Vec<u8> {
        let [red, green, blue, alpha] = color::pack(self.color).components();
        let edge_anchor = match self.anchored_edge {
            Vertical::Top => 0.0,
            Vertical::Center => 0.5,
            Vertical::Bottom => 1.0,
        };
        let uniform_floats: [f32; UNIFORM_FLOATS] = {
            let mut uniform_floats = [0.0; UNIFORM_FLOATS];
            uniform_floats[..WAVEFORM_BANDS].copy_from_slice(&self.bands);
            uniform_floats[12..16].copy_from_slice(&[red, green, blue, alpha]);
            uniform_floats[16..20].copy_from_slice(&[
                bounds.x * scale_factor,
                bounds.y * scale_factor,
                bounds.width * scale_factor,
                bounds.height * scale_factor,
            ]);
            uniform_floats[20..24].copy_from_slice(&[
                self.elapsed_seconds,
                edge_anchor,
                scale_factor,
                0.0,
            ]);
            uniform_floats
        };
        uniform_floats
            .iter()
            .flat_map(|uniform_float| uniform_float.to_ne_bytes())
            .collect()
    }
}

impl Primitive for WaveformPrimitive {
    type Pipeline = WaveformPipeline;

    fn prepare(
        &self,
        pipeline: &mut WaveformPipeline,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        let Some(slot) = pipeline.claim_slot() else {
            return;
        };
        queue.write_buffer(
            &pipeline.uniform_buffer,
            u64::from(slot) * pipeline.slot_stride,
            &self.uniform_bytes(bounds, viewport.scale_factor()),
        );
        self.prepared_slot.store(slot, Ordering::Relaxed);
    }

    fn draw(&self, pipeline: &WaveformPipeline, render_pass: &mut wgpu::RenderPass<'_>) -> bool {
        let slot = self.prepared_slot.load(Ordering::Relaxed);
        if slot == UNPREPARED_SLOT {
            return true;
        }
        let dynamic_offset = u32::try_from(u64::from(slot) * pipeline.slot_stride)
            .expect("the slot capacity keeps uniform offsets within u32");
        render_pass.set_pipeline(&pipeline.render_pipeline);
        render_pass.set_bind_group(0, &pipeline.bind_group, &[dynamic_offset]);
        render_pass.draw(0..3, 0..1);
        true
    }
}

pub(super) struct WaveformPipeline {
    render_pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    slot_stride: u64,
    claimed_slots: u32,
}

impl WaveformPipeline {
    fn claim_slot(&mut self) -> Option<u32> {
        if self.claimed_slots >= SLOT_CAPACITY {
            return None;
        }
        let slot = self.claimed_slots;
        self.claimed_slots += 1;
        Some(slot)
    }
}

impl Pipeline for WaveformPipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let offset_alignment = u64::from(device.limits().min_uniform_buffer_offset_alignment);
        let slot_stride = UNIFORM_BYTES.div_ceil(offset_alignment) * offset_alignment;
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(SHADER_LABEL),
            size: slot_stride * u64::from(SLOT_CAPACITY),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(SHADER_LABEL),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: NonZeroU64::new(UNIFORM_BYTES),
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(SHADER_LABEL),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &uniform_buffer,
                    offset: 0,
                    size: NonZeroU64::new(UNIFORM_BYTES),
                }),
            }],
        });
        Self {
            render_pipeline: waveform_render_pipeline(device, format, &bind_group_layout),
            uniform_buffer,
            bind_group,
            slot_stride,
            claimed_slots: 0,
        }
    }

    fn trim(&mut self) {
        self.claimed_slots = 0;
    }
}

fn waveform_render_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    bind_group_layout: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let shader_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(SHADER_LABEL),
        source: wgpu::ShaderSource::Wgsl(include_str!("standing_wave_trace.wgsl").into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(SHADER_LABEL),
        bind_group_layouts: &[bind_group_layout],
        push_constant_ranges: &[],
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(SHADER_LABEL),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader_module,
            entry_point: Some("covering_triangle"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader_module,
            entry_point: Some("standing_wave_trace"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use iced::wgpu::naga::{
        front::wgsl,
        valid::{Capabilities, ValidationFlags, Validator},
    };

    #[test]
    fn the_standing_wave_shader_parses_and_validates() {
        let shader_module = wgsl::parse_str(include_str!("standing_wave_trace.wgsl"))
            .expect("the waveform shader is valid WGSL");
        Validator::new(ValidationFlags::all(), Capabilities::empty())
            .validate(&shader_module)
            .expect("the waveform shader passes naga validation");
    }
}
