//! A small 3D board renderer every game of the series shares.
//!
//! A game describes its board as a [`Scene`]: things (a mesh, where it stands, its colour
//! and look), a [`Camera`] and the sun. Meshes are made in code ([`mesh`]): turned on a
//! lathe, boxes, flat outlines given a thickness. The camera has no perspective: straight
//! down it is the top view, tilted it is the isometric view, and it turns about the board.
//! [`Renderer`] draws the scene with soft shadows into a texture the interface shows.

pub mod camera;
pub mod math;
pub mod mesh;
mod render;

pub use camera::Camera;
pub use math::{Mat4, Vec3, vec3};
pub use mesh::Mesh;
pub use render::{FORMAT, Look, MeshId, Renderer, Scene, Thing};

/// A GPU with no window, for drawing pictures in tests and tools. `None` when the machine
/// has none to give.
pub fn headless() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::default();
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()
}
