//! `src/sculpt-scatter-items.js` (183 lines). Lane shapes-surface.
//! The six scatter items (blade, tuft, flower, leaf, pebble, twig) as geometries, their outline points and fit.

use crate::buffer::{merge_geometries, Attribute, Box3, Geometry, Mat4};
use crate::noise::{fbm3, SeededRandom};
use crate::three_polyhedron::icosahedron_geometry;

const PI: f64 = std::f64::consts::PI;

/// `scatterItem(name)`: `{ geometry, points, stand, tilt, cover }` (cached in the JS; built anew here is the same).
#[derive(Clone, Debug)]
pub struct ScatterItem {
	pub geometry: Geometry,
	pub bounding_box: Box3,
	pub points: Vec<f64>,
	pub stand: bool,
	pub tilt: f64,
	pub cover: f64,
}

/// `sides` points around (cx, y, cz), ordered so a loft's faces point outward.
fn ring(sides: usize, rx: f64, rz: f64, y: f64, cx: f64, cz: f64, twist: f64) -> Vec<[f64; 3]> {
	(0..sides)
		.map(|i| {
			let angle = twist + (i as f64 / sides as f64) * 2.0 * PI;
			[cx + rx * cc_doc::math::cos(angle), y, cz - rz * cc_doc::math::sin(angle)]
		})
		.collect()
}

/// A closed tube up through `rings` (bottom capped; a one-point last ring is a tip), shaded grey by `shade`.
fn loft(rings: &[Vec<[f64; 3]>], shade: &dyn Fn(f64) -> f64) -> Geometry {
	let (mut positions, mut colours, mut index, mut starts) = (Vec::<f64>::new(), Vec::<f64>::new(), Vec::<u32>::new(), Vec::<u32>::new());
	for (k, points) in rings.iter().enumerate() {
		starts.push((positions.len() / 3) as u32);
		let grey = shade(k as f64 / (rings.len() - 1) as f64);
		for point in points {
			positions.extend_from_slice(point);
			colours.extend_from_slice(&[grey, grey, grey]);
		}
	}
	for k in 0..rings.len() - 1 {
		let (a, b, n) = (starts[k], starts[k + 1], rings[k].len() as u32);
		for i in 0..n {
			let j = (i + 1) % n;
			if rings[k + 1].len() == 1 {
				index.extend_from_slice(&[a + i, a + j, b]);
			} else {
				index.extend_from_slice(&[a + i, a + j, b + j, a + i, b + j, b + i]);
			}
		}
	}
	let first = rings[0].len() as u32;
	let mut i = 1;
	while i + 1 < first {
		index.extend_from_slice(&[starts[0], starts[0] + i + 1, starts[0] + i]);
		i += 1;
	}
	let mut g = Geometry::new();
	g.set_attribute("position", Attribute::new(3, positions.iter().map(|&x| x as f32).collect()));
	g.set_attribute("color", Attribute::new(3, colours.iter().map(|&x| x as f32).collect()));
	g.index = Some(index);
	g
}

fn foot_shade(t: f64) -> f64 {
	0.5 + 0.5 * (t * 1.4).min(1.0)
}

/// `makeRotationX(angle)` etc. as `Matrix4.elements`.
fn rotation_x(a: f64) -> Mat4 {
	let (c, s) = (cc_doc::math::cos(a), cc_doc::math::sin(a));
	[1.0, 0.0, 0.0, 0.0, 0.0, c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0]
}
fn rotation_y(a: f64) -> Mat4 {
	let (c, s) = (cc_doc::math::cos(a), cc_doc::math::sin(a));
	[c, 0.0, -s, 0.0, 0.0, 1.0, 0.0, 0.0, s, 0.0, c, 0.0, 0.0, 0.0, 0.0, 1.0]
}
fn rotation_z(a: f64) -> Mat4 {
	let (c, s) = (cc_doc::math::cos(a), cc_doc::math::sin(a));
	[c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]
}

/// A blade of grass: a flat three-sided spike curving toward +z.
fn blade() -> Geometry {
	let mut rings = Vec::new();
	for k in 0..4 {
		let t = k as f64 / 4.0;
		let width = 0.04 * cc_doc::math::pow(1.0 - t, 0.7);
		rings.push(ring(3, width, width * 0.4, t, 0.0, 0.18 * t * t, PI / 2.0));
	}
	rings.push(vec![[0.0, 1.0, 0.18]]);
	loft(&rings, &foot_shade)
}

/// Six blades fanned out from one root.
fn tuft() -> Geometry {
	let mut random = SeededRandom::new(0x7a1f as f64);
	let mut blades = Vec::new();
	for i in 0..6 {
		let mut one = blade();
		let sy = 0.7 + 0.3 * random.next();
		one.scale(1.3, sy, 1.3);
		let ax = 0.2 + 0.35 * random.next();
		one.apply_matrix4(&rotation_x(ax));
		let ay = (i as f64 / 6.0) * 2.0 * PI + random.next() * 0.6;
		one.apply_matrix4(&rotation_y(ay));
		blades.push(one);
	}
	merge_geometries(&blades).unwrap_or_default()
}

/// A stem with a five-petal head facing +y.
fn flower() -> Geometry {
	let stem = loft(&[ring(4, 0.02, 0.02, 0.0, 0.0, 0.0, 0.0), ring(4, 0.018, 0.018, 0.45, 0.01, 0.02, 0.0), ring(4, 0.016, 0.016, 0.8, 0.0, 0.03, 0.0)], &|_| 0.55);
	let mut petals = Vec::new();
	for i in 0..15 {
		let angle = (i as f64 / 15.0) * 2.0 * PI;
		let r = 0.24 * (0.7 + 0.3 * cc_doc::math::cos(5.0 * angle));
		petals.push([r * cc_doc::math::cos(angle), 0.86, 0.03 - r * cc_doc::math::sin(angle)]);
	}
	let head = loft(&[ring(15, 0.05, 0.05, 0.78, 0.0, 0.03, 0.0), petals, ring(15, 0.09, 0.09, 0.93, 0.0, 0.03, 0.0), vec![[0.0, 0.97, 0.03]]], &|_| 1.0);
	merge_geometries(&[stem, head]).unwrap_or_default()
}

/// A leaf lying on y = 0: a thin arched lens one unit long along z.
fn leaf() -> Geometry {
	let mut rings = Vec::new();
	for k in 0..6 {
		let t = k as f64 / 6.0;
		let half = 0.015f64.max(0.21 * cc_doc::math::pow(cc_doc::math::sin(PI * 1f64.min(0.15 + t)), 0.8));
		rings.push(ring(6, half, 0.02, t, 0.0, -0.07 * cc_doc::math::sin(PI * t), 0.0));
	}
	rings.push(vec![[0.0, 1.0, 0.0]]);
	let mut g = loft(&rings, &|t| 0.8 + 0.2 * t);
	g.apply_matrix4(&rotation_x(PI / 2.0));
	g
}

/// A flattened, faceted stone; the facets read as gravel.
fn pebble() -> Geometry {
	let mut g = icosahedron_geometry(0.5, 1);
	let position = g.attribute_mut("position").unwrap();
	let count = position.count();
	for i in 0..count {
		let [x, y, z] = position.xyz(i);
		let k = 1.0 + 0.2 * fbm3(x * 2.4 + 3.1, y * 2.4 + 1.7, z * 2.4 + 5.3, 11.0);
		position.set_xyz(i, [x * k, y * k * 0.5, z * k * 0.8]);
	}
	g.delete_attribute("uv");
	g.set_attribute("color", Attribute::new(3, vec![1.0; count * 3]));
	g
}

/// A crooked stick with one side branch, lying along x.
fn twig() -> Geometry {
	let stick = |length: f64, radius: f64| {
		let rings: Vec<Vec<[f64; 3]>> = (0..6)
			.map(|k| {
				let t = k as f64 / 5.0;
				let r = radius * (1.0 - 0.5 * t);
				ring(5, r, r, t * length, 0.04 * cc_doc::math::sin(t * 7.3), 0.03 * cc_doc::math::sin(t * 4.1 + 1.0), 0.0)
			})
			.collect();
		loft(&rings, &|_| 0.85)
	};
	let mut branch = stick(0.35, 0.018);
	branch.apply_matrix4(&rotation_x(-0.7));
	branch.translate(0.0, 0.45, 0.0);
	let mut g = merge_geometries(&[stick(1.0, 0.03), branch]).unwrap_or_default();
	g.apply_matrix4(&rotation_z(-PI / 2.0));
	g
}

/// `ITEMS[name]`: builder, stand, tilt, cover.
fn spec(name: &str) -> Option<(fn() -> Geometry, bool, f64, f64)> {
	Some(match name {
		"blade" => (blade as fn() -> Geometry, true, 16.0, 2.2),
		"tuft" => (tuft, true, 6.0, 1.4),
		"flower" => (flower, true, 10.0, 1.4),
		"leaf" => (leaf, false, 18.0, 1.6),
		"pebble" => (pebble, false, 20.0, 1.0),
		"twig" => (twig, false, 5.0, 2.0),
		_ => return None,
	})
}

/// The item's distinct vertices plus their reflections across x = 0, flat [x, y, z, ...]. Distinct as the JS's
/// `${x},${y},${z}` keys are: by value, with -0 and 0 the same key.
fn outline(g: &Geometry) -> Vec<f64> {
	let position = g.attribute("position").unwrap();
	let key = |v: f64| if v == 0.0 { 0u64 } else { v.to_bits() };
	let mut seen = std::collections::HashSet::new();
	let mut points = Vec::new();
	for i in 0..position.count() {
		let [x, y, z] = position.xyz(i);
		for sx in [x, -x] {
			if seen.insert((key(sx), key(y), key(z))) {
				points.extend_from_slice(&[sx, y, z]);
			}
		}
	}
	points
}

/// `scatterItem(name)`. An unknown name panics (the JS throws reading `ITEMS[name].build`).
pub fn scatter_item(name: &str) -> ScatterItem {
	let (build, stand, tilt, cover) = spec(name).unwrap_or_else(|| panic!("Cannot read properties of undefined (reading 'build')"));
	let mut geometry = build();
	let b = geometry.bounding_box();
	geometry.translate(-(b.min[0] + b.max[0]) / 2.0, -b.min[1], if stand { 0.0 } else { -(b.min[2] + b.max[2]) / 2.0 });
	geometry.compute_vertex_normals();
	let bounding_box = geometry.bounding_box();
	let points = outline(&geometry);
	ScatterItem { geometry, bounding_box, points, stand, tilt, cover }
}
