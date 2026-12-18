//! Cases with the values three.js r187's `FBXLoader` gives for the same bytes (run once in Node: `skin.fbx`, an
//! ASCII file with two skinned meshes sharing a bone, a pentagon, two materials, a bind pose and Z up;
//! `box-binary.fbx`, a version 7500 binary file with a compressed vertex array, a turned, moved and scaled model and
//! a child whose negative id the JS reads as 5). The cube files are the Studio's test cubes (test/fixtures).

use super::*;

const SKIN: &[u8] = include_bytes!("skin.fbx");
const BOX: &[u8] = include_bytes!("box-binary.fbx");
const EPS: f64 = 1e-12;

fn near(a: &[f64], b: &[f64], what: &str) {
	assert_eq!(a.len(), b.len(), "{what}");
	for (x, y) in a.iter().zip(b) {
		assert!((x - y).abs() <= EPS, "{what}: {a:?} vs {b:?}");
	}
}

/// test/fixtures/write-cube-fbx.mjs `cubeFbx(height)`.
fn cube_fbx(h: f64) -> String {
	let half = h / 2.0;
	let corners = [[-half, 0.0, -half], [half, 0.0, -half], [half, 0.0, half], [-half, 0.0, half], [-half, h, -half], [half, h, -half], [half, h, half], [-half, h, half]];
	let vertices: Vec<String> = corners.iter().flatten().map(|x| num_str(*x)).collect();
	let quads = [[0, 1, 2, 3], [4, 7, 6, 5], [0, 4, 5, 1], [1, 5, 6, 2], [2, 6, 7, 3], [3, 7, 4, 0]];
	let indices: Vec<String> = quads.iter().flat_map(|q| q.iter().enumerate().map(|(i, v)| if i == 3 { (-(v + 1)).to_string() } else { v.to_string() }).collect::<Vec<_>>()).collect();
	let int = |n: &str, v: i32| format!("\t\tP: \"{n}\", \"int\", \"Integer\", \"\",{v}");
	let mut lines = vec![
		"; FBX 7.4.0 project file".to_string(),
		"; CozyClay test cube".into(),
		"; ----------------------------------------------------".into(),
		"".into(),
		"FBXHeaderExtension:  {".into(),
		"\tFBXHeaderVersion: 1003".into(),
		"\tFBXVersion: 7400".into(),
		"\tCreator: \"CozyClay test fixture\"".into(),
		"}".into(),
		"".into(),
		"GlobalSettings:  {".into(),
		"\tVersion: 1000".into(),
		"\tProperties70:  {".into(),
	];
	for (n, v) in [("UpAxis", 1), ("UpAxisSign", 1), ("FrontAxis", 2), ("FrontAxisSign", 1), ("CoordAxis", 0), ("CoordAxisSign", 1)] {
		lines.push(int(n, v));
	}
	lines.extend([
		"\t\tP: \"UnitScaleFactor\", \"double\", \"Number\", \"\",1".to_string(),
		"\t}".into(),
		"}".into(),
		"Objects:  {".into(),
		"\tGeometry: 1000001, \"Geometry::Cube\", \"Mesh\" {".into(),
		format!("\t\tVertices: *{} {{", vertices.len()),
		format!("\t\t\ta: {}", vertices.join(",")),
		"\t\t}".into(),
		format!("\t\tPolygonVertexIndex: *{} {{", indices.len()),
		format!("\t\t\ta: {}", indices.join(",")),
		"\t\t}".into(),
		"\t\tGeometryVersion: 124".into(),
		"\t}".into(),
		"\tModel: 1000002, \"Model::Cube\", \"Mesh\" {".into(),
		"\t\tVersion: 232".into(),
		"\t\tProperties70:  {".into(),
		"\t\t\tP: \"Lcl Translation\", \"Lcl Translation\", \"\", \"A\",0,0,0".into(),
		"\t\t\tP: \"Lcl Rotation\", \"Lcl Rotation\", \"\", \"A\",0,0,0".into(),
		"\t\t\tP: \"Lcl Scaling\", \"Lcl Scaling\", \"\", \"A\",1,1,1".into(),
		"\t\t}".into(),
		"\t}".into(),
		"}".into(),
		"Connections:  {".into(),
		"\t;Model::Cube, Model::RootNode".into(),
		"\tC: \"OO\",1000002,0".into(),
		"\tC: \"OO\",1000001,1000002".into(),
		"}".into(),
	]);
	lines.join("\n") + "\n"
}

#[test]
fn cubes_measure_their_height_and_a_flat_one_has_none() {
	for h in [1.0, 50.0, 0.01] {
		let b = parse(cube_fbx(h).as_bytes()).unwrap().bounds();
		assert!((b.1[1] - b.0[1] - h).abs() < 1e-6, "height {h}: {b:?}");
		assert_eq!(b.0[1], 0.0);
	}
	// every face of a flat cube has no area: the ear cutter keeps no triangle, the box stays empty
	let flat = parse(cube_fbx(0.0).as_bytes()).unwrap().bounds();
	assert!(!(flat.1[1] - flat.0[1]).is_finite());
}

#[test]
fn ascii_skin_case_builds_the_loaders_tree() {
	let m = parse(SKIN).unwrap();
	let b = m.bounds();
	near(&b.0, &[-0.4000000059604645, -0.6369855282011371, -0.724885599412848], "min");
	near(&b.1, &[1.495191625797022, 1.5000000000000002, -0.2688765721231795], "max");
	let order = m.traverse();
	let names: Vec<&str> = order.iter().map(|i| m.nodes[*i].name.as_str()).collect();
	assert_eq!(names, ["", "Armature", "Hips", "Hips", "Spine", "Head", "Body_A", "BodyB"]);
	let kinds: Vec<Kind> = order.iter().map(|i| m.nodes[*i].kind).collect();
	assert_eq!(kinds, [Kind::Group, Kind::Group, Kind::Bone, Kind::Bone, Kind::Bone, Kind::Bone, Kind::SkinnedMesh, Kind::SkinnedMesh]);
	let parents: Vec<i64> = order.iter().map(|i| m.nodes[*i].parent.map_or(-1, |p| order.iter().position(|x| *x == p).unwrap() as i64)).collect();
	assert_eq!(parents, [-1, 0, 1, 2, 2, 4, 0, 0]);
	let want: [([f64; 3], [f64; 4], [f64; 3]); 6] = [
		([0.0, 0.0, 0.0], [-0.7071067811865475, 0.0, 0.0, 0.7071067811865476], [1.0; 3]),
		([0.0, 0.0, 0.5], [0.0, 0.0, 0.0, 1.0], [1.0; 3]),
		([0.0, 1.0, 0.0], [-0.7071067811865475, 0.0, 0.0, 0.7071067811865476], [1.0; 3]),
		([0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]),
		([0.0, 0.5, 0.0], [0.12767944069578063, 0.14487812541736916, 0.2392983377447303, 0.9515485246437886], [1.0; 3]),
		([-0.3350354970930963, -0.13532720763709627, 1.2646888006781465], [0.5825634160695853, -0.2716537822741844, -0.06676517241775075, 0.7631294127377698], [1.0; 3]),
	];
	for (k, (p, q, s)) in want.iter().enumerate() {
		let (pp, qq, ss) = m.nodes[order[k]].trs();
		near(&pp, p, &format!("position {k}"));
		near(&qq, q, &format!("quaternion {k}"));
		near(&ss, s, &format!("scale {k}"));
	}
	let a = &m.nodes[order[6]];
	let g = a.geometry.as_ref().unwrap();
	assert_eq!(g.positions.len(), 12);
	near(&g.positions[0], &[0.6000000238418579, 2.0, 0.20000000298023224], "first");
	near(&g.positions[11], &[1.100000023841858, 0.0, 0.0], "last");
	assert_eq!(g.groups, vec![(0, 9, 0), (9, 3, 1)]);
	near(&g.normals[0], &[0.0, 0.0, 1.0], "normal");
	near(&g.uvs[1], &[0.0, 1.0], "uv");
	near(&g.skin_weight[0], &[0.5, 0.5, 0.0, 0.0], "weights");
	assert_eq!(a.materials.iter().map(|x| (x.kind, x.name.as_str(), x.opacity, x.transparent)).collect::<Vec<_>>(), [("MeshPhongMaterial", "Red", 0.75, true), ("MeshLambertMaterial", "Blue", 1.0, false)]);
	near(&a.materials[0].color, &[0.6038273388475408, 0.01002282557165656, 0.01002282557165656], "red");
	let skin = a.skin.as_ref().unwrap();
	assert_eq!(skin.bind_matrix, Some(IDENTITY4));
	let bone_names: Vec<&str> = skin.bones.iter().map(|b| m.nodes[*b].name.as_str()).collect();
	assert_eq!(bone_names, ["Hips", "Spine"]);
	// the first skin's Hips is the copy nested under the second skin's
	assert_eq!(skin.bones[0], order[3]);
	let bb = &m.nodes[order[7]];
	assert_eq!(bb.geometry.as_ref().unwrap().positions.len(), 3);
	assert_eq!(bb.skin.as_ref().unwrap().bones, vec![order[2]]);
}

#[test]
fn binary_box_reads_compressed_arrays_and_transforms() {
	let m = parse(BOX).unwrap();
	let b = m.bounds();
	near(&b.0, &[0.29289321881345254, 2.0, 2.2928932188134525], "min");
	near(&b.1, &[1.7071067811865475, 3.0, 3.7071067811865475], "max");
	let order = m.traverse();
	assert_eq!(order.iter().map(|i| m.nodes[*i].name.as_str()).collect::<Vec<_>>(), ["", "Box", "Odd"]);
	assert_eq!(order.iter().map(|i| m.nodes[*i].kind).collect::<Vec<_>>(), [Kind::Group, Kind::Mesh, Kind::Group]);
	let (p, q, s) = m.nodes[order[1]].trs();
	near(&p, &[1.0, 2.0, 3.0], "box position");
	near(&q, &[0.0, 0.3826834323650898, 0.0, 0.9238795325112867], "box turn");
	near(&s, &[1.0, 0.5, 1.0], "box scale");
	let (p, q, s) = m.nodes[order[2]].trs();
	near(&p, &[0.0, 1.0, 0.0], "odd position");
	near(&q, &[0.0, 0.0, 0.7071067811865475, 0.7071067811865476], "odd turn");
	near(&s, &[2.0, 0.5, 1.0], "odd scale");
	let g = m.nodes[order[1]].geometry.as_ref().unwrap();
	assert_eq!(g.positions.len(), 36);
	near(&g.positions[0], &[0.5, 0.0, 0.5], "first");
	near(&g.positions[35], &[-0.5, 2.0, -0.5], "last");
	let mat = &m.nodes[order[1]].materials[0];
	assert_eq!((mat.kind, mat.name.as_str()), ("MeshPhongMaterial", "__DEFAULT"));
	near(&mat.color, &[0.6038273388475408; 3], "default grey");
	// the measures read the same file
	let scene = scene_of(&m);
	let w = scene.world_box();
	near(&w.0, &b.0, "measured min");
	near(&w.1, &b.1, "measured max");
}

#[test]
fn int64_reads_as_the_js_reads_it() {
	let mut bytes = (-4294967291i64).to_le_bytes().to_vec();
	bytes.extend((-5i64).to_le_bytes());
	bytes.extend(123456789012i64.to_le_bytes());
	let mut r = BinaryReader::new(&bytes);
	assert_eq!(r.get_int64().unwrap(), 5.0);
	assert_eq!(r.get_int64().unwrap(), -5.0);
	assert_eq!(r.get_int64().unwrap(), 123456789012.0);
	assert!(r.get_int64().is_err());
}

#[test]
fn format_checks_follow_the_js() {
	// this head puts a sampled character where "Kaydara\FBX\Binary\\" has the same one: not ASCII to the loader
	let head = "; FBX 7.4.0 project file\n; skin case\n\nFBXHeaderExtension:  {\n\tFBXVersion: 7400\n}\nGlobalSettings:  {\n\tProperties70:  {\n\t\tP: \"UpAxis\", \"int\", \"Integer\", \"\",2\n\t\tP: \"AmbientColor\", \"ColorRGB\", \"Color\", \"\",0,0,0\n\t}\n}\nObjects:  {\n\tGeometry: 10, \"Geometry::A\", \"Mesh\" {\n";
	assert_eq!(parse(head.as_bytes()).unwrap_err(), "THREE.FBXLoader: Unknown format.");
	let text = cube_fbx(1.0).replace("FBXVersion: 7400", "FBXVersion: 6100");
	assert_eq!(parse(text.as_bytes()).unwrap_err(), "THREE.FBXLoader: FBX version not supported, FileVersion: 6100");
	let mut old = BINARY_MAGIC.to_vec();
	old.extend([0x1a, 0]);
	old.extend(6100u32.to_le_bytes());
	assert!(parse(&old).unwrap_err().contains("FileVersion: 6100"));
	assert!(parse(b"\x89PNG\r\n\x1a\n").is_err());
}

#[test]
fn an_embedded_picture_is_the_materials_map() {
	let text = cube_fbx(1.0).replace(
		"\tModel: 1000002,",
		"\tVideo: 7, \"Video::Tex\", \"Clip\" {\n\t\tRelativeFilename: \"dir\\\\tex.png\"\n\t\tContent: ,\n\t\t\"AAEC\"\n\t}\n\tTexture: 8, \"Texture::Tex\", \"\" {\n\t\tFileName: \"tex.png\"\n\t\tProperties70:  {\n\t\t\tP: \"WrapModeU\", \"enum\", \"\", \"\",1\n\t\t}\n\t}\n\tMaterial: 9, \"Material::Skin\", \"\" {\n\t\tShadingModel: \"Phong\"\n\t}\n\tModel: 1000002,",
	);
	let text = text.replace("\tC: \"OO\",1000001,1000002", "\tC: \"OO\",1000001,1000002\n\tC: \"OO\",7,8\n\tC: \"OP\",8,9, \"DiffuseColor\"\n\tC: \"OO\",9,1000002");
	let m = parse(text.as_bytes()).unwrap();
	assert_eq!(m.images.len(), 1);
	assert_eq!((m.images[0].mime.as_str(), m.images[0].bytes.as_slice()), ("image/png", &[0u8, 1, 2][..]));
	assert_eq!(m.textures.len(), 1);
	assert_eq!((m.textures[0].image, m.textures[0].wrap_s, m.textures[0].wrap_t), (0, 1001, 1000));
	let mesh = m.traverse().into_iter().find(|i| m.nodes[*i].kind == Kind::Mesh).unwrap();
	assert_eq!(m.nodes[mesh].materials[0].map, Some(0));
	assert_eq!(m.nodes[mesh].materials[0].name, "Skin");
}

#[test]
fn fit_keeps_the_roots_turn() {
	let m = parse(SKIN).unwrap();
	let (position, quaternion, scale) = m.fit(2.0);
	near(&quaternion, &[-0.7071067811865475, 0.0, 0.0, 0.7071067811865476], "turn");
	let b = m.world_box_at(&compose(position, quaternion, scale));
	assert!((b.1[1] - b.0[1] - 2.0).abs() < 1e-9 && b.0[1].abs() < 1e-9, "{b:?}");
}

#[test]
fn text_parser_reads_properties_and_lines_as_the_js() {
	assert_eq!(split_lines("\na\r\n\r\nb\n"), ["", "a", "b", ""]);
	let (id, name, kind) = parse_node_attr(&["12".into(), "Model::Hips".into(), "LimbNode".into()]);
	assert!(matches!(id, V::Num(n) if n == 12.0));
	assert_eq!((name.as_str(), kind.as_deref()), ("Hips", Some("LimbNode")));
	let (id, _, kind) = parse_node_attr(&["*24".into(), "x".into()]);
	assert!(matches!(id, V::Str(t) if &*t == "*24"));
	assert_eq!(kind, None);
	assert_eq!(get_euler_order(&V::Num(4.0)), Some("YXZ"));
	assert_eq!(get_euler_order(&V::Num(6.0)), Some("ZYX"));
	assert_eq!(get_euler_order(&V::Num(9.0)), None);
	let o = new_obj();
	for k in ["30", "b", "4", "a", "-1"] {
		set(&o, k, V::Undef).unwrap();
	}
	let V::Obj(o) = o else { unreachable!() };
	assert_eq!(o.borrow().for_in().iter().map(|k| k.to_string()).collect::<Vec<_>>(), ["4", "30", "b", "a", "-1"]);
}
