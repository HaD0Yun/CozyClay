//! The pass graph's proof (PORT-BIND.md): an empty draw list (background only) and the same list with one unlit
//! quad, each drawn through every pass of `graph::PASSES` on this machine's device and read back; prints what each
//! pass did and checks the pixels. `cargo run -j 2 -p cc-gpu --example graph-frame -- [out.png]`
use cc_gpu::device::GpuRenderer;
use cc_gpu::frame::*;
use cc_gpu::Gpu;

fn list(with_quad: bool) -> DrawList {
	let base = MaterialBase { opacity: 1.0, transparent: false, side: Side::Front, blend: Blend::Normal, depth_test: true, depth_write: true, alpha_test: 0.0, vertex_colors: false, polygon_offset: None, tone_mapped: true, fog: true };
	let mesh = Mesh { positions: vec![[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]], normals: vec![[0.0, 0.0, 1.0]; 4], uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], indices: vec![0, 1, 2, 0, 2, 3], topology: Some(Topology::Triangles), ..Default::default() };
	let ident = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
	DrawList {
		meshes: if with_quad { vec![mesh] } else { vec![] },
		textures: vec![],
		materials: if with_quad { vec![Material::Basic { base, color: [1.0, 0.0, 0.0], map: None }] } else { vec![] },
		items: if with_quad { vec![Item { mesh: MeshId(0), transform: ident, materials: vec![MaterialId(0)], pick: PickId(1), pick_sub: 0, visible: true, cast_shadow: false, receive_shadow: false, outline: false, render_order: 0, layer: Layer::Both }] } else { vec![] },
		lights: vec![],
		camera: Camera { world: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 3.0, 1.0], projection: Projection::Perspective { fov_y_deg: 45.0, aspect: 1.0, near: 0.1, far: 100.0, zoom: 1.0 }, lens: None, frame_aspect: None },
		look: Look { tone_mapping: ToneMapping::None, exposure: 1.0, srgb_output: true, shadows: ShadowKind::Off, background: Background::Color([0.0, 0.0, 1.0]), environment: None, environment_intensity: 1.0, fog: None, samples: 4, pixel_ratio: 1.0, letterbox: [0.0; 3], passes: vec![] },
		overlays: vec![],
		layer: Layer::PictureOnly,
		ext: Default::default(),
	}
}

fn main() {
	let out = std::env::args().nth(1);
	let gpu = Gpu::headless().expect("device");
	let info = gpu.info();
	let mut r = GpuRenderer::new(gpu);
	let target = Target { width: 64, height: 64 };
	let mut failed = false;
	for (name, l) in [("empty", list(false)), ("quad", list(true))] {
		let f = cc_gpu::graph::draw(&mut r, &l, target).expect("graph");
		let log: Vec<String> = f.log.iter().map(|(p, what)| if what.is_empty() { p.to_string() } else { format!("{p}: {what}") }).collect();
		drop(f);
		let px = cc_gpu::graph::render_color(&mut r, &l, target).expect("render");
		let at = |x: u32, y: u32| {
			let i = ((y * px.width + x) * 4) as usize;
			[px.rgba[i], px.rgba[i + 1], px.rgba[i + 2], px.rgba[i + 3]]
		};
		let (corner, centre) = (at(0, 0), at(32, 32));
		let want_centre = if name == "quad" { [255, 0, 0, 255] } else { [0, 0, 255, 255] };
		let ok = corner == [0, 0, 255, 255] && centre == want_centre;
		failed |= !ok;
		println!("{name}: {} {} | passes {} | corner {:?} centre {:?} | {}", info.backend, info.name, log.join(", "), corner, centre, if ok { "ok" } else { "DIFFERS" });
		if let (Some(o), "quad") = (&out, name) {
			std::fs::write(o, cc_gpu::png::encode_rgba(px.width, px.height, &px.rgba)).expect("png");
		}
	}
	if failed {
		std::process::exit(1);
	}
}
