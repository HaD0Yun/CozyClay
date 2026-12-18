//! Exercise the same imported assets, lights and materials that stills and
//! movies use. The browser suite checks the corresponding pixels after import.
use cc_doc::json::parse;
use cc_gpu::frame::{DrawList, Material, Side};
use cc_view::scene::sh_assets::{put_model, put_picture, Snapshot};
use cc_viewport::capture::{still_list, still_of};

fn draw(renderer: &str, clay: bool) -> DrawList {
	let text = format!(r#"{{
		"scenes":{{"activeSceneId":"s","scenes":[{{"id":"s","stage":{{"characters":[],"floor":false}},
		"objects":[{{"id":"object","assetId":"asset","renderer":"{renderer}","clay":{clay},
			"x":0,"y":0,"z":0,"rot":0,"height":2,"footprint":{{"width":1}}}}]}}]}}
	}}"#);
	let doc = parse(&text).unwrap();
	let request = parse(r#"{"width":128,"height":128,"camera":{"position":[0,1,4],"quaternion":[0,0,0,1],"fov":45}}"#).unwrap();
	let still = still_of(&doc, &request).unwrap();
	still_list(&doc, &still).unwrap().0
}

#[test]
fn a_cutout_keeps_its_row_order_alpha_cut_and_depth_on_both_sides() {
	Snapshot::default().with(|| {
		let mut pixels = vec![0u8; 120 * 240 * 4];
		pixels[..4].copy_from_slice(&[220, 40, 40, 255]);
		pixels[120 * 239 * 4..][..4].copy_from_slice(&[30, 200, 40, 255]);
		assert!(put_picture("asset", 120, 240, &pixels));
		let list = draw("cutout", false);
		let (base, texture) = list.materials.iter().find_map(|material| {
			let Material::Standard { base, map: Some(id), .. } = material else { return None };
			let texture = &list.textures[id.0 as usize];
			(texture.width == 120 && texture.height == 240).then_some((base, texture))
		}).expect("the cutout texture is bound");
		assert!(texture.srgb);
		assert_eq!(texture.rgba, pixels);
		assert_eq!(base.side, Side::Double);
		assert!(base.depth_write && !base.transparent);
		assert_eq!(base.alpha_test, 0.15);
	});
}

#[test]
fn a_mesh_without_normals_is_lit_with_both_file_and_clay_materials() {
	let glb = include_bytes!("../../../../../test/fixtures/unit-cube.glb");
	let fbx = include_bytes!("../../../../../test/fixtures/unit-cube.fbx");
	let obj = include_bytes!("../../../../../test/fixtures/unit-cube.obj");
	Snapshot::default().with(|| {
		for (kind, bytes, flat) in [
			("model/gltf-binary", glb.as_slice(), true),
			("model/fbx", fbx.as_slice(), true),
			("model/obj", obj.as_slice(), false),
		] {
			put_model("asset", kind, bytes).unwrap();
			for clay in [false, true] {
				let list = draw("mesh", clay);
				let shading: Vec<_> = list.materials.iter().filter_map(|m| match m {
					Material::Standard { flat_shading, .. } => Some(*flat_shading),
					_ => None,
				}).collect();
				assert_eq!(shading, [flat], "{kind}, clay={clay}");
			}
		}
	});
}
