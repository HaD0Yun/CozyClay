//! What a device keeps from one draw to the next: the vertex and index buffers of the list's meshes, its textures
//! and background cubes on the GPU, and the meshes' bounding spheres, found again by their content.
//!
//! three.js uploads a geometry or a texture once and draws it again from the GPU until it changes
//! (`WebGLGeometries`, `WebGLTextures`), and computes a geometry's bounding sphere once (`computeBoundingSphere`).
//! The draw lists cc-gpu draws are rebuilt for every frame, so without this every pass of every frame uploaded every
//! mesh and texture again and measured every mesh again: a video of a scene of many made objects took seconds a
//! frame. Here an upload is kept under the content it was made from (a 128-bit hash of the bytes) and the device it
//! is on, and handed out again while the same content is drawn.
//!
//! A draw of a list is a frame ([`frame`]): the content keys of the list's meshes and textures are hashed once per
//! frame (the list is borrowed for the whole frame, so its arrays cannot move or change), and what a frame of that
//! device did not draw is let go (destroyed: a WebGPU object is freed when destroyed or collected, not when dropped)
//! when the device's next frame begins. Outside a frame nothing is kept and every call makes its own.
mod resources;
pub use resources::{made, target, Picture};

use crate::device::GpuRenderer;
use crate::frame::{DrawList, Mesh, Texture};
use std::cell::RefCell;
use std::collections::HashMap;

/// A content key: two independent 64-bit hashes over the same words.
pub type Key = [u64; 2];

/// A mesh on the GPU: its vertex buffer, its index buffer (none: drawn in order) and the count drawn.
pub type Uploaded = (wgpu::Buffer, Option<wgpu::Buffer>, u32);

/// A texture on the GPU: its view, its sampler and, for a mip-mapped texture, its anisotropic sampler; with the
/// texture itself (to destroy it when let go).
pub type TextureOnGpu = (wgpu::TextureView, wgpu::Sampler, Option<wgpu::Sampler>, wgpu::Texture);

/// A background cube on the GPU: its cube view and the texture.
pub type CubeOnGpu = (wgpu::TextureView, wgpu::Texture);

/// The vertex layout an upload was made for (each pass interleaves its own attributes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Layout {
	/// device.rs: position, normal, uv, colour
	Full,
	/// graph/prepass.rs: position, normal
	PositionNormal,
	/// graph/shadow_maps.rs: position, uv
	PositionUv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
	Mesh(Layout),
	Texture,
	Cube,
}

enum Held {
	Mesh(Uploaded),
	Texture(TextureOnGpu),
	Cube(CubeOnGpu),
}

impl Held {
	fn destroy(self) {
		match self {
			Held::Mesh((vb, ib, _)) => {
				vb.destroy();
				if let Some(ib) = ib {
					ib.destroy();
				}
			}
			Held::Texture((_, _, _, t)) | Held::Cube((_, t)) => t.destroy(),
		}
	}
}

/// What one device holds: its frame count and the uploads with the frame that last drew them.
#[derive(Default)]
pub(crate) struct Uploads {
	resources: resources::Resources,
	frame: u64,
	held: HashMap<(Kind, Key), (Held, u64)>,
}

/// The list a frame draws, by the address and length of its arrays, with the keys hashed so far.
struct Open {
	uploads: Uploads,
	// Only compare this address during the borrow in frame(). Clones or
	// other devices, even those with the same wgpu ID, cannot share state.
	device: *const wgpu::Device,
	meshes: (usize, usize),
	textures: (usize, usize),
	mesh_keys: Vec<Option<Key>>,
	texture_keys: Vec<Option<Key>>,
}

/// The bounding spheres measured, by mesh content; emptied when it holds more than this many.
const SPHERES_HELD: usize = 4096;

thread_local! {
	static OPEN: RefCell<Vec<Open>> = const { RefCell::new(Vec::new()) };
	static SPHERES: RefCell<HashMap<Key, ([f64; 3], f64)>> = RefCell::new(HashMap::new());
	/// copies of a frame's list alive now ([`Copied`]): their meshes' and textures' arrays and the frame they read
	static COPIES: RefCell<Vec<((usize, usize), (usize, usize), usize)>> = const { RefCell::new(Vec::new()) };
}

struct Hasher {
	a: u64,
	b: u64,
	n: u64,
}

impl Hasher {
	fn new(tag: u64) -> Hasher {
		Hasher { a: 0x243f_6a88_85a3_08d3 ^ tag, b: 0x1319_8a2e_0370_7344 ^ tag.rotate_left(32), n: 0 }
	}
	fn word(&mut self, w: u64) {
		self.a = (self.a.rotate_left(5) ^ w).wrapping_mul(0x517c_c1b7_2722_0a95);
		self.b = (self.b ^ w.rotate_left(29)).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(31);
		self.n += 1;
	}
	fn floats(&mut self, v: &[f32]) {
		self.word(v.len() as u64);
		let mut pairs = v.chunks_exact(2);
		for p in &mut pairs {
			self.word(p[0].to_bits() as u64 | (p[1].to_bits() as u64) << 32);
		}
		if let [x] = pairs.remainder() {
			self.word(x.to_bits() as u64);
		}
	}
	fn bytes(&mut self, v: &[u8]) {
		self.word(v.len() as u64);
		let mut words = v.chunks_exact(8);
		for w in &mut words {
			self.word(u64::from_le_bytes([w[0], w[1], w[2], w[3], w[4], w[5], w[6], w[7]]));
		}
		let rest = words.remainder();
		if !rest.is_empty() {
			let mut last = [0u8; 8];
			last[..rest.len()].copy_from_slice(rest);
			self.word(u64::from_le_bytes(last));
		}
	}
	fn finish(&self) -> Key {
		// splitmix64's finaliser over each lane and the count
		let mix = |mut z: u64| {
			z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
			z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
			z ^ (z >> 31)
		};
		[mix(self.a ^ self.n), mix(self.b.wrapping_add(self.n.rotate_left(17)))]
	}
}

fn flat<const N: usize>(v: &[[f32; N]]) -> &[f32] {
	// an array of [f32; N] is laid out as N * len f32s
	// SAFETY: [f32; N] has the size and alignment of N f32s and no padding
	unsafe { std::slice::from_raw_parts(v.as_ptr().cast::<f32>(), v.len() * N) }
}

/// The content key of a mesh's buffers: positions, normals, uvs, colours and indices (topology and groups are how it
/// is drawn, not what is uploaded).
pub fn mesh_key(mesh: &Mesh) -> Key {
	let mut h = Hasher::new(1);
	h.floats(flat(&mesh.positions));
	h.floats(flat(&mesh.normals));
	h.floats(flat(&mesh.uvs));
	h.floats(flat(&mesh.colors));
	h.word(mesh.indices.len() as u64);
	let mut pairs = mesh.indices.chunks_exact(2);
	for p in &mut pairs {
		h.word(p[0] as u64 | (p[1] as u64) << 32);
	}
	if let [x] = pairs.remainder() {
		h.word(*x as u64);
	}
	h.finish()
}

/// A cheap check that a mesh is the one a key was named for (`Extras::mesh_keys`): its arrays' lengths and a few
/// positions and indices spread over them.
pub fn mesh_check(mesh: &Mesh) -> Key {
	let mut h = Hasher::new(3);
	for n in [mesh.positions.len(), mesh.normals.len(), mesh.uvs.len(), mesh.colors.len(), mesh.indices.len()] {
		h.word(n as u64);
	}
	let p = flat(&mesh.positions);
	for k in 0..16 {
		if let Some(x) = p.get(k * p.len() / 16) {
			h.word(x.to_bits() as u64);
		}
		if let Some(x) = mesh.indices.get(k * mesh.indices.len() / 16) {
			h.word(*x as u64);
		}
	}
	if let Some(x) = p.last() {
		h.word(x.to_bits() as u64);
	}
	h.finish()
}

/// The content key of a texture's upload: its size, bytes, colour space, wrap and filter (its transform is a
/// uniform, not part of the upload).
pub fn texture_key(t: &Texture) -> Key {
	let mut h = Hasher::new(2);
	h.word(t.width as u64 | (t.height as u64) << 32);
	h.word(t.srgb as u64 | (t.wrap[0] as u64) << 8 | (t.wrap[1] as u64) << 16 | (t.filter as u64) << 24);
	h.bytes(&t.rgba);
	h.finish()
}

fn array<T>(v: &[T]) -> (usize, usize) {
	(v.as_ptr() as usize, v.len())
}

/// Runs `body` as one frame of `device` drawing `list`: what the device kept and did not draw in its last frame is
/// let go first. Frames may nest (a pass drawing a list of its own).
pub(crate) fn frame<T>(renderer: &mut GpuRenderer, list: &DrawList, body: impl FnOnce(&mut GpuRenderer) -> T) -> T {
	// Keep GPU resources on their renderer between draws. Thread-local destructors can run
	// after wgpu's lock tracking has shut down, when dropping a buffer would abort the process.
	let mut uploads = std::mem::take(&mut renderer.uploads);
	uploads.frame += 1;
	uploads.retire_targets();
	let now = uploads.frame;
	let gone: Vec<_> = uploads.held.iter().filter(|(_, (_, last))| last + 1 < now).map(|(k, _)| *k).collect();
	for k in gone {
		if let Some((held, _)) = uploads.held.remove(&k) {
			held.destroy();
		}
	}
	// the keys the list's producer named (`Extras::mesh_keys`) are the frame's from the start
	let mut mesh_keys = vec![None; list.meshes.len()];
	for (id, key, check) in &list.ext.mesh_keys {
		if let (Some(slot), Some(mesh)) = (mesh_keys.get_mut(id.0 as usize), list.meshes.get(id.0 as usize)) {
			if mesh_check(mesh) == *check {
				*slot = Some(*key);
			}
		}
	}
	OPEN.with(|o| o.borrow_mut().push(Open { uploads, device: &renderer.gpu.device, meshes: array(&list.meshes), textures: array(&list.textures), mesh_keys, texture_keys: vec![None; list.textures.len()] }));
	struct Close<'a>(&'a mut GpuRenderer);
	impl Drop for Close<'_> {
		fn drop(&mut self) {
			self.0.uploads = OPEN.with(|o| o.borrow_mut().pop().unwrap().uploads);
		}
	}
	let close = Close(renderer);
	body(close.0)
}

/// Look up the owning frame, never a process-wide device ID. The address
/// stays valid for the duration of the draw and is never dereferenced.
fn with_uploads<T>(device: &wgpu::Device, f: impl FnOnce(&mut Uploads) -> T) -> Option<T> {
	OPEN.with(|d| {
		let mut frames = d.borrow_mut();
		let owner = frames.iter_mut().rfind(|o| std::ptr::eq(o.device, device))?;
		Some(f(&mut owner.uploads))
	})
}

/// The key of mesh `id` of the list a frame draws, hashed once per frame.
fn frame_key(frame: usize, id: usize) -> Option<Key> {
	let (memo, meshes) = OPEN.with(|o| {
		let o = o.borrow();
		let f = &o[frame];
		(f.mesh_keys.get(id).copied().flatten(), f.meshes)
	});
	if memo.is_some() {
		return memo;
	}
	// SAFETY: the frame's list is borrowed by `frame` for as long as the frame is open, so its meshes are where and
	// what they were when it opened
	let mesh = unsafe { std::slice::from_raw_parts(meshes.0 as *const Mesh, meshes.1) }.get(id)?;
	let k = mesh_key(mesh);
	OPEN.with(|o| o.borrow_mut()[frame].mesh_keys[id] = Some(k));
	Some(k)
}

/// The open frame whose keys `list` reads: the frame drawing it, or the frame whose list it is a [`Copied`] of.
fn frame_of(list: &DrawList) -> Option<usize> {
	let at = array(&list.meshes);
	if let Some(i) = OPEN.with(|o| o.borrow().iter().rposition(|f| f.meshes == at)) {
		return Some(i);
	}
	COPIES.with(|c| c.borrow().iter().rev().find(|(m, _, _)| *m == at).map(|(_, _, of)| *of))
}

/// The key of mesh `id` of `list`: the frame's (hashed once per frame) when `list` is a frame's list or a copy of
/// it, else hashed now.
fn key_of_mesh(list: &DrawList, id: usize) -> Option<Key> {
	let mesh = list.meshes.get(id)?;
	match frame_of(list) {
		Some(f) => frame_key(f, id),
		None => Some(mesh_key(mesh)),
	}
}

/// A copy of a frame's list that a pass draws with its own materials, items or look (glass panes, the depth veil,
/// a finish's beauty list, the composite's furniture): its meshes and textures are the frame list's, in the same
/// order and unchanged, so it reads the frame's keys instead of hashing its own. Holds the copy (read only) and
/// stops reading the frame's keys when dropped.
pub struct Copied<'a> {
	list: DrawList,
	shared: bool,
	/// the meshes and textures are `of`'s own arrays ([`Copied::shared`]), never dropped nor changed here
	aliased: bool,
	_of: std::marker::PhantomData<&'a DrawList>,
}

/// `of` without its meshes and textures (left empty): the parts a pass changes in a copy it draws with `of`'s meshes
/// and textures ([`Copied::shared`]), made without copying their arrays.
pub fn shell(of: &DrawList) -> DrawList {
	DrawList { meshes: Vec::new(), textures: Vec::new(), materials: of.materials.clone(), items: of.items.clone(), lights: of.lights.clone(), camera: of.camera.clone(), look: of.look.clone(), overlays: of.overlays.clone(), layer: of.layer, ext: of.ext.clone() }
}

impl<'a> Copied<'a> {
	/// `shell` ([`shell`] of `of`, changed in anything but its meshes and textures) drawn with `of`'s meshes and
	/// textures themselves: no array is copied, and the copy reads the frame's keys as `of` does (same arrays).
	pub fn shared(of: &'a DrawList, shell: DrawList) -> Copied<'a> {
		let mut list = shell;
		// SAFETY: the two vectors point at `of`'s arrays, which `of` (borrowed for 'a, as long as this copy lives)
		// keeps where and what they are; the copy is only read (Deref, no DerefMut) and its aliases are forgotten, not
		// dropped, when it goes (Drop)
		unsafe {
			list.meshes = Vec::from_raw_parts(of.meshes.as_ptr() as *mut Mesh, of.meshes.len(), of.meshes.capacity());
			list.textures = Vec::from_raw_parts(of.textures.as_ptr() as *mut Texture, of.textures.len(), of.textures.capacity());
		}
		Copied { list, shared: false, aliased: true, _of: std::marker::PhantomData }
	}

	/// `copy`, made from `of` by changing anything but its meshes and textures. A copy whose arrays do not line up
	/// with `of`'s, or of a list no frame draws, keeps no keys.
	pub fn of(of: &DrawList, copy: DrawList) -> Copied<'a> {
		let lines_up = copy.meshes.len() == of.meshes.len()
			&& copy.textures.len() == of.textures.len()
			&& copy.meshes.iter().zip(&of.meshes).all(|(a, b)| a.positions.len() == b.positions.len() && a.normals.len() == b.normals.len() && a.uvs.len() == b.uvs.len() && a.colors.len() == b.colors.len() && a.indices.len() == b.indices.len())
			&& copy.textures.iter().zip(&of.textures).all(|(a, b)| a.width == b.width && a.height == b.height && a.rgba.len() == b.rgba.len());
		let frame = if lines_up { frame_of(of) } else { None };
		if let Some(f) = frame {
			COPIES.with(|c| c.borrow_mut().push((array(&copy.meshes), array(&copy.textures), f)));
		}
		Copied { list: copy, shared: frame.is_some(), aliased: false, _of: std::marker::PhantomData }
	}
}

impl std::ops::Deref for Copied<'_> {
	type Target = DrawList;
	fn deref(&self) -> &DrawList {
		&self.list
	}
}

impl Drop for Copied<'_> {
	fn drop(&mut self) {
		if self.aliased {
			std::mem::forget(std::mem::take(&mut self.list.meshes));
			std::mem::forget(std::mem::take(&mut self.list.textures));
		}
		if self.shared {
			let at = array(&self.list.meshes);
			COPIES.with(|c| {
				let mut c = c.borrow_mut();
				if let Some(i) = c.iter().rposition(|(m, _, _)| *m == at) {
					c.remove(i);
				}
			});
		}
	}
}

fn key_of_texture(list: &DrawList, id: usize) -> Option<Key> {
	let t = list.textures.get(id)?;
	let at = array(&list.textures);
	let frame = OPEN.with(|o| o.borrow().iter().rposition(|f| f.textures == at)).or_else(|| COPIES.with(|c| c.borrow().iter().rev().find(|(_, x, _)| *x == at).map(|(_, _, of)| *of)));
	let Some(f) = frame else { return Some(texture_key(t)) };
	if let Some(k) = OPEN.with(|o| o.borrow()[f].texture_keys.get(id).copied().flatten()) {
		return Some(k);
	}
	let k = texture_key(t);
	OPEN.with(|o| {
		if let Some(slot) = o.borrow_mut()[f].texture_keys.get_mut(id) {
			*slot = Some(k);
		}
	});
	Some(k)
}

/// Whether a frame of `device` is open (only then is anything kept).
fn open_on(device: &wgpu::Device) -> bool {
	OPEN.with(|o| o.borrow().iter().any(|f| std::ptr::eq(f.device, device)))
}

/// What `device` keeps under `(kind, key)`, or `make` made now and kept.
fn kept<T>(device: &wgpu::Device, kind: Kind, key: Key, unwrap: impl Fn(&Held) -> Option<T>, make: impl FnOnce() -> (Held, T)) -> T {
	let found = with_uploads(device, |on| {
		let now = on.frame;
		let (held, last) = on.held.get_mut(&(kind, key))?;
		*last = now;
		unwrap(held)
	}).flatten();
	if let Some(t) = found {
		return t;
	}
	let (held, t) = make();
	with_uploads(device, |on| {
		if let Some((old, _)) = on.held.insert((kind, key), (held, on.frame)) {
			old.destroy();
		}
	});
	t
}

/// Mesh `id` of `list` on `device` in `layout`: the buffers kept from an earlier draw of the same content, or
/// `make`'s, kept while a frame is open.
pub fn mesh(device: &wgpu::Device, list: &DrawList, id: usize, layout: Layout, make: impl FnOnce(&wgpu::Device, &Mesh) -> Uploaded) -> Uploaded {
	let mesh = &list.meshes[id];
	if !open_on(device) {
		return make(device, mesh);
	}
	let Some(key) = key_of_mesh(list, id) else { return make(device, mesh) };
	kept(
		device,
		Kind::Mesh(layout),
		key,
		|h| match h {
			Held::Mesh(u) => Some(u.clone()),
			_ => None,
		},
		|| {
			let u = make(device, mesh);
			(Held::Mesh(u.clone()), u)
		},
	)
}

/// Texture `id` of `list` on `device`: the upload kept from an earlier draw of the same content, or `make`'s.
pub fn texture(device: &wgpu::Device, list: &DrawList, id: usize, make: impl FnOnce(&Texture) -> TextureOnGpu) -> TextureOnGpu {
	let t = &list.textures[id];
	if !open_on(device) {
		return make(t);
	}
	let Some(key) = key_of_texture(list, id) else { return make(t) };
	kept(
		device,
		Kind::Texture,
		key,
		|h| match h {
			Held::Texture(u) => Some(u.clone()),
			_ => None,
		},
		|| {
			let u = make(t);
			(Held::Texture(u.clone()), u)
		},
	)
}

/// The background cube made from texture `id` of `list` (an equirectangular picture) on `device`: kept from an
/// earlier draw of the same picture, or `make`'s.
pub fn cube(device: &wgpu::Device, list: &DrawList, id: usize, make: impl FnOnce(&Texture) -> CubeOnGpu) -> CubeOnGpu {
	let t = &list.textures[id];
	if !open_on(device) {
		return make(t);
	}
	let Some(key) = key_of_texture(list, id) else { return make(t) };
	kept(
		device,
		Kind::Cube,
		key,
		|h| match h {
			Held::Cube(u) => Some(u.clone()),
			_ => None,
		},
		|| {
			let u = make(t);
			(Held::Cube(u.clone()), u)
		},
	)
}

/// The bounding sphere of mesh `id` of `list` (`measure`, three's `computeBoundingSphere`): measured once per
/// content while a frame is open, else now.
pub fn sphere(list: &DrawList, id: usize, measure: impl FnOnce(&Mesh) -> ([f64; 3], f64)) -> ([f64; 3], f64) {
	let mesh = &list.meshes[id];
	let in_frame = OPEN.with(|o| !o.borrow().is_empty());
	if !in_frame {
		return measure(mesh);
	}
	let Some(key) = key_of_mesh(list, id) else { return measure(mesh) };
	if let Some(s) = SPHERES.with(|s| s.borrow().get(&key).copied()) {
		return s;
	}
	let s = measure(mesh);
	SPHERES.with(|m| {
		let mut m = m.borrow_mut();
		if m.len() >= SPHERES_HELD {
			m.clear();
		}
		m.insert(key, s);
	});
	s
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::frame::{Filter, Wrap};

	fn tri(z: f32) -> Mesh {
		Mesh { positions: vec![[0.0, 0.0, z], [1.0, 0.0, z], [0.0, 1.0, z]], indices: vec![0, 1, 2], ..Default::default() }
	}

	#[test]
	fn a_key_follows_the_content() {
		assert_eq!(mesh_key(&tri(0.0)), mesh_key(&tri(0.0)));
		assert_ne!(mesh_key(&tri(0.0)), mesh_key(&tri(0.5)));
		// the same floats moved from one attribute to another are another mesh
		let a = Mesh { positions: vec![[1.0, 2.0, 3.0]], ..Default::default() };
		let b = Mesh { normals: vec![[1.0, 2.0, 3.0]], ..Default::default() };
		assert_ne!(mesh_key(&a), mesh_key(&b));
		// indices count, in order
		let mut c = tri(0.0);
		c.indices = vec![0, 2, 1];
		assert_ne!(mesh_key(&tri(0.0)), mesh_key(&c));
		// how it is drawn is not part of the upload
		let mut d = tri(0.0);
		d.groups = vec![(0, 3, 0)];
		assert_eq!(mesh_key(&tri(0.0)), mesh_key(&d));
	}

	#[test]
	fn a_shared_copy_reads_the_same_arrays_and_keys() {
		let a = list(vec![tri(0.0), tri(0.5)]);
		let mut s = shell(&a);
		s.look.exposure = 2.0;
		assert!(s.meshes.is_empty());
		let gpu = match crate::Gpu::headless() { Ok(g) => g, Err(_) => return };
		let mut renderer = GpuRenderer::new(gpu);
		frame(&mut renderer, &a, |_| {
			let copy = Copied::shared(&a, s);
			assert_eq!(copy.meshes.as_ptr(), a.meshes.as_ptr());
			assert_eq!(copy.meshes[1].positions, a.meshes[1].positions);
			assert_eq!(copy.look.exposure, 2.0);
			assert_eq!(key_of_mesh(&copy, 1), Some(mesh_key(&a.meshes[1])));
		});
		// the original is whole after the copy went
		assert_eq!(a.meshes.len(), 2);
		assert_eq!(a.meshes[0].positions[1], [1.0, 0.0, 0.0]);
	}

	#[test]
	fn a_named_key_is_taken_only_for_the_mesh_it_was_named_for() {
		let (a, b) = (tri(0.0), tri(0.5));
		let mut l = list(vec![a.clone(), b.clone()]);
		// a wrong key named for mesh 0 with mesh 0's check is taken (the producer's word); for mesh 1 with mesh 0's check, not
		let wrong = [1u64, 2];
		l.ext.mesh_keys = vec![(crate::frame::MeshId(0), wrong, mesh_check(&a)), (crate::frame::MeshId(1), wrong, mesh_check(&a))];
		let gpu = match crate::Gpu::headless() { Ok(g) => g, Err(_) => return };
		let mut renderer = GpuRenderer::new(gpu);
		frame(&mut renderer, &l, |_| {
			assert_eq!(key_of_mesh(&l, 0), Some(wrong));
			assert_eq!(key_of_mesh(&l, 1), Some(mesh_key(&b)));
		});
		assert_ne!(mesh_check(&a), mesh_check(&b));
	}

	#[test]
	fn a_texture_key_reads_what_is_uploaded() {
		let t = Texture { width: 2, height: 1, rgba: vec![1, 2, 3, 4, 5, 6, 7, 8], srgb: true, wrap: [Wrap::Clamp, Wrap::Clamp], filter: Filter::Linear, repeat: [1.0, 1.0], offset: [0.0, 0.0], rotation: 0.0 };
		let mut moved = t.clone();
		moved.offset = [0.5, 0.0];
		assert_eq!(texture_key(&t), texture_key(&moved));
		let mut data = t.clone();
		data.srgb = false;
		assert_ne!(texture_key(&t), texture_key(&data));
		let mut other = t.clone();
		other.rgba[7] = 9;
		assert_ne!(texture_key(&t), texture_key(&other));
		let mut tall = t.clone();
		(tall.width, tall.height) = (1, 2);
		assert_ne!(texture_key(&t), texture_key(&tall));
	}

	fn list(meshes: Vec<Mesh>) -> DrawList {
		use crate::frame::*;
		let cam = Camera { world: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0], projection: Projection::Perspective { fov_y_deg: 50.0, aspect: 1.0, near: 0.1, far: 10.0, zoom: 1.0 }, lens: None, frame_aspect: None };
		DrawList {
			meshes,
			textures: vec![],
			materials: vec![],
			items: vec![],
			lights: vec![],
			camera: cam,
			look: Look { tone_mapping: ToneMapping::None, exposure: 1.0, srgb_output: true, shadows: ShadowKind::Off, background: Background::Color([0.0; 3]), environment: None, environment_intensity: 1.0, fog: None, samples: 4, pixel_ratio: 1.0, letterbox: [0.0; 3], passes: vec![] },
			overlays: vec![],
			layer: Layer::ViewOnly,
			ext: Default::default(),
		}
	}

	// The three below in turn: run as parallel tests, each opening its own device, a run once spun without end.
	#[test]
	fn on_a_device() {
		a_sphere_is_measured_once_per_content_in_frames();
		an_upload_is_kept_while_drawn_and_let_go_after();
		a_copy_reads_its_frames_keys_while_it_lives();
	}

	#[cfg(not(target_arch = "wasm32"))]
	#[test]
	fn resources_follow_their_renderer() {
		fn portable<T: Send + Sync>() {}
		portable::<GpuRenderer>();
		let (Ok(a), Ok(b)) = (crate::Gpu::headless(), crate::Gpu::headless()) else { return };
		let (mut a, mut b) = (GpuRenderer::new(a), GpuRenderer::new(b));
		let l = list(vec![]);
		let make = |r: &GpuRenderer, n| made(&r.gpu.device, "test", 0, || n);
		// Outside a frame no object is kept.
		assert_eq!(*make(&a, 1), 1);
		assert_eq!(*make(&a, 2), 2);
		let owner = frame(&mut a, &l, |a| {
			let nested = made(&a.gpu.device, "nested", 0, || *make(a, 3));
			assert_eq!(*nested, 3);
			assert_eq!(*make(a, 4), 3);
			assert_eq!(*make(&b, 5), 5);
			assert_eq!(*made(&a.gpu.device, "test", 1, || 6), 6);
			assert_eq!(*made(&a.gpu.device, "test", 0, || 7u64), 7);
			frame(&mut b, &l, |b| {
				assert_eq!(*make(b, 8), 8);
				assert_eq!(*make(a, 9), 3);
			});
			std::sync::Arc::downgrade(&made(&a.gpu.device, "owner", 0, || 10))
		});
		assert_eq!(*frame(&mut a, &l, |a| make(a, 11)), 3);
		assert_eq!(*frame(&mut b, &l, |b| make(b, 12)), 8);
		assert_eq!(*owner.upgrade().unwrap(), 10);
		drop(a);
		assert!(owner.upgrade().is_none());
	}

	fn a_sphere_is_measured_once_per_content_in_frames() {
		let a = list(vec![tri(0.0), tri(0.0)]);
		let measured = std::cell::Cell::new(0);
		let measure = |m: &Mesh| {
			measured.set(measured.get() + 1);
			crate::order::bounding_sphere(m)
		};
		// outside a frame: every call measures
		sphere(&a, 0, measure);
		sphere(&a, 0, measure);
		assert_eq!(measured.get(), 2);
		let Ok(gpu) = crate::Gpu::headless() else { return };
		measured.set(0);
		let mut renderer = GpuRenderer::new(gpu);
		frame(&mut renderer, &a, |_| {
			// the two meshes are the same content: one measure for both, over two calls each
			for id in [0, 1, 0, 1] {
				assert_eq!(sphere(&a, id, measure), crate::order::bounding_sphere(&a.meshes[id]));
			}
		});
		assert_eq!(measured.get(), 1);
	}

	fn an_upload_is_kept_while_drawn_and_let_go_after() {
		let Ok(gpu) = crate::Gpu::headless() else { return };
		let made = std::cell::Cell::new(0);
		let up = |device: &wgpu::Device, m: &Mesh| -> Uploaded {
			made.set(made.get() + 1);
			let vb = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 16, usage: wgpu::BufferUsages::VERTEX, mapped_at_creation: false });
			(vb, None, m.positions.len() as u32)
		};
		let first = list(vec![tri(0.0)]);
		// outside a frame nothing is kept
		mesh(&gpu.device, &first, 0, Layout::Full, up);
		mesh(&gpu.device, &first, 0, Layout::Full, up);
		assert_eq!(made.get(), 2);
		made.set(0);
		let mut renderer = GpuRenderer::new(gpu);
		frame(&mut renderer, &first, |r| {
			mesh(&r.gpu.device, &first, 0, Layout::Full, up);
			mesh(&r.gpu.device, &first, 0, Layout::Full, up);
			// another layout is another upload
			mesh(&r.gpu.device, &first, 0, Layout::PositionUv, up);
		});
		assert_eq!(made.get(), 2);
		// a new list of the same content, next frame: kept
		let again = list(vec![tri(0.0)]);
		frame(&mut renderer, &again, |r| mesh(&r.gpu.device, &again, 0, Layout::Full, up));
		assert_eq!(made.get(), 2);
		// other content: made
		let moved = list(vec![tri(1.0)]);
		frame(&mut renderer, &moved, |r| mesh(&r.gpu.device, &moved, 0, Layout::Full, up));
		assert_eq!(made.get(), 3);
		// the first content was drawn two frames ago (not in the last one): let go, so made again
		frame(&mut renderer, &again, |r| mesh(&r.gpu.device, &again, 0, Layout::Full, up));
		frame(&mut renderer, &again, |r| mesh(&r.gpu.device, &again, 0, Layout::Full, up));
		assert_eq!(made.get(), 4);
		assert!(OPEN.with(|o| o.borrow().is_empty()));
		assert_eq!(renderer.uploads.held.len(), 1);
	}

	fn a_copy_reads_its_frames_keys_while_it_lives() {
		let Ok(gpu) = crate::Gpu::headless() else { return };
		let a = list(vec![tri(0.0), tri(1.0)]);
		let mut renderer = GpuRenderer::new(gpu);
		frame(&mut renderer, &a, |_| {
			let mut changed = a.clone();
			changed.items.clear();
			let copy = Copied::of(&a, changed);
			assert_eq!(frame_of(&copy), Some(frame_of(&a).unwrap()));
			assert_eq!(key_of_mesh(&copy, 1), Some(mesh_key(&a.meshes[1])));
			let at = array(&copy.meshes);
			drop(copy);
			assert!(COPIES.with(|c| c.borrow().iter().all(|(m, _, _)| *m != at)));
			// a copy whose meshes do not line up reads no frame's keys
			let mut grown = a.clone();
			grown.meshes.push(tri(2.0));
			let other = Copied::of(&a, grown);
			assert_eq!(frame_of(&other), None);
			assert_eq!(key_of_mesh(&other, 2), Some(mesh_key(&tri(2.0))));
		});
		// outside a frame a copy is shared with nothing
		let outside = Copied::of(&a, a.clone());
		assert_eq!(frame_of(&outside), None);
	}
}
