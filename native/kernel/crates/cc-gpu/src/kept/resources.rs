//! Per-renderer resources for the passes. A wgpu device ID is local to its
//! instance, so a process-wide map keyed by device can hand out foreign objects.
use super::{with_uploads, Uploads};
use std::any::{Any, TypeId};
use std::collections::HashMap;

#[cfg(target_arch = "wasm32")]
use std::rc::Rc as Shared;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc as Shared;

#[cfg(target_arch = "wasm32")]
type Object = Shared<dyn Any>;
#[cfg(not(target_arch = "wasm32"))]
type Object = Shared<dyn Any + Send + Sync>;

#[derive(Default)]
pub(super) struct Resources {
	objects: HashMap<(&'static str, u64, TypeId), Object>,
	targets: Vec<Target>,
}

/// A pass names everything its constructor reads besides the device. Build
/// outside the borrow because the constructor can ask for other objects.
pub fn made<T: 'static + wgpu::WasmNotSendSync>(device: &wgpu::Device, name: &'static str, variant: u64, make: impl FnOnce() -> T) -> Shared<T> {
	let key = (name, variant, TypeId::of::<T>());
	let found = with_uploads(device, |u| u.resources.objects.get(&key).cloned());
	if let Some(Some(object)) = found {
		return object.downcast().expect("object indexed by TypeId");
	}
	let object = Shared::new(make());
	if found.is_some() {
		with_uploads(device, |u| u.resources.objects.insert(key, object.clone()));
	}
	object
}

type TargetKey = (wgpu::Extent3d, u32, u32, wgpu::TextureDimension, wgpu::TextureFormat, wgpu::TextureUsages, Vec<wgpu::TextureFormat>);

struct Target {
	key: TargetKey,
	texture: Shared<wgpu::Texture>,
	last: u64,
}

/// A picture that can be drawn over again once its last reader is done.
/// Hold this handle until the commands reading the texture have been submitted.
#[derive(Clone)]
pub struct Picture(Shared<wgpu::Texture>);

impl std::ops::Deref for Picture {
	type Target = wgpu::Texture;
	fn deref(&self) -> &Self::Target {
		&self.0
	}
}

impl From<wgpu::Texture> for Picture {
	fn from(texture: wgpu::Texture) -> Self {
		Self(Shared::new(texture))
	}
}

/// A pass clears each target before sampling it. Never lend the same texture
/// twice in one frame, or while a previous picture is still in use.
pub fn target(device: &wgpu::Device, desc: &wgpu::TextureDescriptor) -> wgpu::Texture {
	with_uploads(device, |u| {
		let key = (desc.size, desc.mip_level_count, desc.sample_count, desc.dimension, desc.format, desc.usage, desc.view_formats.to_vec());
		let targets = &mut u.resources.targets;
		if let Some(t) = targets.iter_mut().find(|t| t.last != u.frame && t.key == key && Shared::strong_count(&t.texture) == 1) {
			t.last = u.frame;
			return (*t.texture).clone();
		}
		let texture = device.create_texture(desc);
		targets.push(Target { key, texture: Shared::new(texture.clone()), last: u.frame });
		texture
	}).unwrap_or_else(|| device.create_texture(desc))
}

impl Uploads {
	pub(super) fn retire_targets(&mut self) {
		self.resources.targets.retain(|t| {
			if t.last + 2 >= self.frame {
				return true;
			}
			// Destroy idle WebGPU textures promptly. A late reader owns its
			// picture until it drops it, even after the renderer is gone.
			if Shared::strong_count(&t.texture) == 1 {
				t.texture.destroy();
			}
			false
		});
	}

	pub(crate) fn picture(&self, texture: wgpu::Texture) -> Picture {
		match self.resources.targets.iter().find(|t| *t.texture == texture) {
			Some(t) => Picture(t.texture.clone()),
			None => texture.into(),
		}
	}

	/// Public owned textures may outlive any number of frames and may be
	/// destroyed by their caller. Their storage must never be recycled.
	pub(crate) fn release(&mut self, texture: &wgpu::Texture) {
		self.resources.targets.retain(|t| *t.texture != *texture);
	}

	pub(crate) fn release_frame(&mut self) {
		self.resources.targets.retain(|t| t.last != self.frame);
	}
}
