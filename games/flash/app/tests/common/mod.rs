//! What the tests share: Ruffle's own test movies, a GPU device like the window's, a folder
//! for pictures.
#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::Arc;

use agon_flash::movie::descriptors;
use ruffle_render_wgpu::descriptors::Descriptors;

/// One of Ruffle's own test movies, from the copy cargo keeps of its source.
pub fn ruffle_test(name: &str) -> Option<PathBuf> {
    let cargo = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cargo")))?;
    for entry in std::fs::read_dir(cargo.join("git/checkouts")).ok()?.flatten() {
        if entry.file_name().to_string_lossy().starts_with("ruffle-") {
            let dir = entry.path().join("f9325c1/tests/tests/swfs").join(name);
            if dir.join("test.swf").exists() {
                return Some(dir);
            }
        }
    }
    None
}

/// A device asked for the way the window asks for its own.
pub fn device() -> Option<Arc<Descriptors>> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
    let (device, queue) = pollster::block_on(adapter.request_device(&agon_flash::movie::device_descriptor(&adapter))).ok()?;
    Some(descriptors(instance, adapter, device, queue))
}

pub fn out(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target/check/flash");
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

