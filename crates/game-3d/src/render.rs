//! Draws a scene into a picture on the GPU: the light's depth first (for shadows), then
//! the scene with four samples a pixel, resolved into a texture the interface can show.

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::camera::Camera;
use crate::math::{Mat4, Vec3, vec3};
use crate::mesh::{Mesh, Vertex};

/// A mesh the renderer holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MeshId(usize);

/// How a thing is shaded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    /// A plain surface; `shine` 0 is matte, 1 polished.
    Solid { shine: f32 },
    /// Wood, with its grain.
    Wood { shine: f32 },
    /// A flat mark in its own colour (a tinted square, a dot).
    Mark,
    /// Nothing but the shadow that falls on it: the table under the board.
    ShadowOnly,
}

/// One thing in the scene.
#[derive(Clone, Copy, Debug)]
pub struct Thing {
    pub mesh: MeshId,
    pub transform: Mat4,
    /// sRGB, 0 to 1.
    pub colour: [f32; 3],
    /// 0 is a mirror, 1 chalk.
    pub rough: f32,
    pub look: Look,
}

#[derive(Clone, Debug)]
pub struct Scene {
    pub things: Vec<Thing>,
    pub camera: Camera,
    /// From the scene toward the sun.
    pub to_light: Vec3,
    /// How far from the middle things reach: the shadow covers that much.
    pub reach: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    model: [[f32; 4]; 4],
    colour: [f32; 4],
    look: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    light_proj: [[f32; 4]; 4],
    to_light: [f32; 4],
    to_viewer: [f32; 4],
    sky: [f32; 4],
    floor_light: [f32; 4],
    sun: [f32; 4],
}

struct GpuMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

struct Targets {
    size: [u32; 2],
    colour: wgpu::TextureView,
    depth: wgpu::TextureView,
    resolved_texture: wgpu::Texture,
    resolved: wgpu::TextureView,
}

/// Plain eight bits a channel, holding colours as the screen shows them (the shader encodes
/// them): what egui expects of a texture it is given.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
const SHADOW_SIZE: u32 = 2048;

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    shadow_globals: wgpu::Buffer,
    bind: wgpu::BindGroup,
    shadow_bind: wgpu::BindGroup,
    shadow_view: wgpu::TextureView,
    meshes: Vec<GpuMesh>,
    instances: wgpu::Buffer,
    instance_room: usize,
    targets: Option<Targets>,
}

fn linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

impl Renderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Renderer {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("game-3d"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let uniform_entry = wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("game-3d scene"),
            entries: &[
                uniform_entry,
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("game-3d shadow"),
            entries: &[uniform_entry],
        });
        let vertex_layouts = [
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Instance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![
                    2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4,
                    6 => Float32x4, 7 => Float32x4
                ],
            }),
        ];
        let depth_state = |bias: wgpu::DepthBiasState| wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias,
        };
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("game-3d scene"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("game-3d scene"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vertex"),
                buffers: &vertex_layouts,
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fragment"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(depth_state(wgpu::DepthBiasState::default())),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        let shadow_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("game-3d shadow"),
            bind_group_layouts: &[Some(&shadow_layout)],
            immediate_size: 0,
        });
        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("game-3d shadow"),
            layout: Some(&shadow_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("shadow_vertex"),
                buffers: &vertex_layouts,
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: None,
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(depth_state(wgpu::DepthBiasState {
                constant: 2,
                slope_scale: 2.0,
                clamp: 0.0,
            })),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let uniform = |label: &str| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: std::mem::size_of::<Globals>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let globals = uniform("game-3d globals");
        let shadow_globals = uniform("game-3d shadow globals");
        let shadow_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("game-3d shadow"),
            size: wgpu::Extent3d {
                width: SHADOW_SIZE,
                height: SHADOW_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_view = shadow_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("game-3d shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("game-3d scene"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
            ],
        });
        let shadow_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("game-3d shadow"),
            layout: &shadow_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: shadow_globals.as_entire_binding(),
            }],
        });
        let instance_room = 512;
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("game-3d instances"),
            size: (instance_room * std::mem::size_of::<Instance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Renderer {
            device: device.clone(),
            queue: queue.clone(),
            pipeline,
            shadow_pipeline,
            globals,
            shadow_globals,
            bind,
            shadow_bind,
            shadow_view,
            meshes: Vec::new(),
            instances,
            instance_room,
            targets: None,
        }
    }

    /// Takes a mesh onto the GPU.
    pub fn mesh(&mut self, mesh: &Mesh) -> MeshId {
        let vertices = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("game-3d vertices"),
            contents: bytemuck::cast_slice(&mesh.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let indices = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("game-3d indices"),
            contents: bytemuck::cast_slice(&mesh.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        self.meshes.push(GpuMesh {
            vertices,
            indices,
            count: mesh.indices.len() as u32,
        });
        MeshId(self.meshes.len() - 1)
    }

    fn targets(&mut self, size: [u32; 2]) -> bool {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return false;
        }
        let extent = wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        };
        let texture = |label: &str, format, samples, usage| {
            self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent,
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        let colour = texture("game-3d colour", FORMAT, SAMPLES, wgpu::TextureUsages::RENDER_ATTACHMENT);
        let depth = texture("game-3d depth", DEPTH, SAMPLES, wgpu::TextureUsages::RENDER_ATTACHMENT);
        let resolved_texture = texture(
            "game-3d picture",
            FORMAT,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
        );
        self.targets = Some(Targets {
            size,
            colour: view(&colour),
            depth: view(&depth),
            resolved: view(&resolved_texture),
            resolved_texture,
        });
        true
    }

    /// Draws the scene `width` by `height` pixels. Returns the picture, and whether it is a
    /// new texture (the size changed) that whoever shows it must take up again.
    pub fn render(&mut self, width: u32, height: u32, scene: &Scene) -> (&wgpu::TextureView, bool) {
        let size = [width.clamp(8, 4096), height.clamp(8, 4096)];
        let fresh = self.targets(size);

        // Things of one mesh stand together in the instance buffer.
        let mut order: Vec<usize> = (0..scene.things.len()).collect();
        order.sort_by_key(|&i| scene.things[i].mesh);
        let data: Vec<Instance> = order
            .iter()
            .map(|&i| {
                let thing = &scene.things[i];
                let (kind, shine) = match thing.look {
                    Look::Solid { shine } => (0.0, shine),
                    Look::Wood { shine } => (1.0, shine),
                    Look::Mark => (2.0, 0.0),
                    Look::ShadowOnly => (3.0, 0.0),
                };
                let [r, g, b] = thing.colour;
                Instance {
                    model: thing.transform.0,
                    colour: [linear(r), linear(g), linear(b), thing.rough],
                    look: [kind, shine, 0.0, 0.0],
                }
            })
            .collect();
        if data.len() > self.instance_room {
            self.instance_room = data.len().next_power_of_two();
            self.instances = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("game-3d instances"),
                size: (self.instance_room * std::mem::size_of::<Instance>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !data.is_empty() {
            self.queue
                .write_buffer(&self.instances, 0, bytemuck::cast_slice(&data));
        }

        // The sun's own view of the scene, for its shadows.
        let to_light = scene.to_light.normalized();
        let side = to_light.cross(Vec3::UP).normalized();
        let side = if side.length() < 0.5 { vec3(1.0, 0.0, 0.0) } else { side };
        let above = side.cross(to_light).normalized();
        let reach = scene.reach * 1.45;
        let light_proj = Mat4::orthographic(reach, reach, 1.0, 80.0)
            * Mat4::view(to_light * 40.0, side, above, to_light);
        let camera = &scene.camera;
        let to_viewer = -camera.forward();
        let globals = Globals {
            view_proj: camera.view_projection().0,
            light_proj: light_proj.0,
            to_light: [to_light.x, to_light.y, to_light.z, 0.0],
            to_viewer: [to_viewer.x, to_viewer.y, to_viewer.z, 0.0],
            sky: [0.58, 0.60, 0.64, 0.0],
            floor_light: [0.30, 0.29, 0.28, 0.0],
            sun: [0.66, 0.64, 0.60, 0.0],
        };
        self.queue
            .write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        self.queue
            .write_buffer(&self.shadow_globals, 0, bytemuck::bytes_of(&globals));

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("game-3d") });
        let targets = self.targets.as_ref().expect("made above");
        let draw = |pass: &mut wgpu::RenderPass<'_>, with_shadow_only: bool| {
            pass.set_vertex_buffer(1, self.instances.slice(..));
            let mut start = 0usize;
            while start < order.len() {
                let mesh = scene.things[order[start]].mesh;
                let mut end = start;
                while end < order.len() && scene.things[order[end]].mesh == mesh {
                    end += 1;
                }
                // The table catches shadows; it casts none.
                let skip = !with_shadow_only
                    && scene.things[order[start]].look == Look::ShadowOnly;
                if let Some(gpu) = self.meshes.get(mesh.0)
                    && !skip
                    && gpu.count > 0
                {
                    pass.set_vertex_buffer(0, gpu.vertices.slice(..));
                    pass.set_index_buffer(gpu.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..gpu.count, 0, start as u32..end as u32);
                }
                start = end;
            }
        };
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("game-3d shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.shadow_pipeline);
            pass.set_bind_group(0, &self.shadow_bind, &[]);
            draw(&mut pass, false);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("game-3d scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &targets.colour,
                    depth_slice: None,
                    resolve_target: Some(&targets.resolved),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            draw(&mut pass, true);
        }
        self.queue.submit([encoder.finish()]);
        (&self.targets.as_ref().expect("made above").resolved, fresh)
    }

    /// The last picture as bytes (RGBA, premultiplied), for saving and for tests.
    pub fn read(&self) -> Option<(u32, u32, Vec<u8>)> {
        let targets = self.targets.as_ref()?;
        let [width, height] = targets.size;
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("game-3d read"),
            size: u64::from(row * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("game-3d read") });
        encoder.copy_texture_to_buffer(
            targets.resolved_texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
        let mapped = slice.get_mapped_range().ok()?;
        let mut out = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            let start = (y * row) as usize;
            out.extend_from_slice(&mapped[start..start + (width * 4) as usize]);
        }
        Some((width, height, out))
    }
}
