//! A look drawn over a rig character's bones.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/lowvis/studio/skin-pose.js 64` (jointBones, fingerBones, handsClosed, followBones)
//! - `src/lowvis/studio/skin.jsx 38` (LowvisSkin: the rig's meshes hidden, `(LOOKS[look] ?? LOOKS.block)({ tint,
//!   colour })` in their place, scaled by the character's scale, posed from the bones at every matrix update)
//! - `src/poses.js` normalizeBoneName, `src/lowvis/studio/take.js` MIDDLE_BIND
//!
//! Measured by: the look meshes of every rig character in the dumps, posed from the same dump's bone world matrices:
//! world vertices within 1e-5 of the character's size (at least 1 m), the nodes' kinds and visibility (which hand shape
//! shows) the same.
use crate::fragment::Fragment;
use crate::looks::{apply_m4, decompose, f32r, q_invert, q_mul, rig17, Look, IDENTITY, JOINT_COUNT, M4, Q};
use crate::measure::CaseResult;
use crate::rig::{by_id, dump_rigs, each_capture, local_of, skeleton};
use cc_doc::math as m;
use std::collections::HashMap;

/// poses.js `normalizeBoneName`: letters and digits only, lower case.
pub fn normalize_bone_name(name: &str) -> String {
	name.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_lowercase()
}

/// `jointBones(rig)`: per lowvis joint, the index (into `names`, traversal order) of the first bone whose normalized name
/// is the joint's or ends with it. `names` are the rig's bones in traversal order.
pub fn joint_bones(names: &[String]) -> Vec<Option<usize>> {
	let mut first: Vec<(String, usize)> = vec![];
	for (i, n) in names.iter().enumerate() {
		let name = normalize_bone_name(n);
		if !first.iter().any(|(k, _)| *k == name) {
			first.push((name, i));
		}
	}
	rig17()
		.joints
		.iter()
		.map(|joint| {
			let target = normalize_bone_name(joint);
			first.iter().find(|(name, _)| *name == target || name.ends_with(&target)).map(|(_, i)| *i)
		})
		.collect()
}

/// `fingerBones(rig)`: the middle finger's first bone of each hand, [Left, Right].
pub fn finger_bones(names: &[String]) -> [Option<usize>; 2] {
	let mut out = [None, None];
	for (i, n) in names.iter().enumerate() {
		for (s, side) in ["Left", "Right"].iter().enumerate() {
			if out[s].is_none() && normalize_bone_name(n).ends_with(&normalize_bone_name(&format!("{side}HandMiddle1"))) {
				out[s] = Some(i);
			}
		}
	}
	out
}

/// `Math.acos`, from the workspace's atan2 (only a threshold reads it).
fn acos(x: f64) -> f64 {
	m::atan2(m::sqrt((1.0 - x) * (1.0 + x)), x)
}

/// `handsClosed(fingers)`: per hand, whether its middle finger's local turn is past 37.5 degrees from its bind turn.
pub fn hands_closed(finger_local: [Option<Q>; 2]) -> [bool; 2] {
	let closed = 37.5 * m::PI / 180.0;
	let sk = skeleton("x-bot-tpose").expect("x-bot rig");
	let mut out = [false; 2];
	for (s, side) in ["Left", "Right"].iter().enumerate() {
		let Some(q) = finger_local[s] else { continue };
		let i = sk.raw_names.iter().position(|n| *n == format!("{side}HandMiddle1")).unwrap();
		let b = sk.local_quat[i];
		out[s] = 2.0 * acos(1f64.min((q[0] * b[0] + q[1] * b[1] + q[2] * b[2] + q[3] * b[3]).abs())) > closed;
	}
	out
}

/// followBones' pose of one update: joint positions (divided by `scale`) and quaternions (world turn from rest), as
/// the Float32Arrays the JS writes them into. `bones` the joint bones' world matrices.
pub fn pose_from_bones(bones: &[Option<M4>], scale_: f64) -> (Vec<f64>, Vec<f64>) {
	let rig = rig17();
	let mut pos = vec![0.0; JOINT_COUNT * 3];
	let mut quat = vec![0.0; JOINT_COUNT * 4];
	for (j, b) in bones.iter().enumerate() {
		let Some(w) = b else { continue };
		for k in 0..3 {
			pos[j * 3 + k] = f32r(w[12 + k] / scale_);
		}
		let (_, q, _) = decompose(w);
		let r = rig.source_rest_quat[j];
		let q = q_mul(q, q_invert([r[0], r[1], r[2], r[3]]));
		for k in 0..4 {
			quat[j * 4 + k] = f32r(q[k]);
		}
	}
	(pos, quat)
}

/// The look's figure following a rig's bones: `bones` the world matrices of the 17 joint bones (jointBones order),
/// `closed` the hands the take holds closed, at `scale`.
pub fn follow_bones(look: &str, tint: Option<&str>, colour: Option<&str>, bones: &[crate::frame::Mat4], scale_: f64, closed: [bool; 2]) -> Fragment {
	let bones: Vec<Option<M4>> = bones.iter().map(|b| Some(b.map(|x| x as f64))).collect();
	match posed_look(look, tint, colour, &bones, scale_, closed) {
		Some(l) => l.fragment(),
		None => Fragment::default(),
	}
}

/// skin.jsx's body posed by followBones: `(LOOKS[look] ?? LOOKS.block)({ tint, colour })`, scaled, posed.
pub fn posed_look(look: &str, tint: Option<&str>, colour: Option<&str>, bones: &[Option<M4>], scale_: f64, closed: [bool; 2]) -> Option<Look> {
	let mut body = match crate::looks::build(look, tint, colour) {
		Some(b) => b.ok()?,
		None => crate::looks::build("block", tint, colour)?.ok()?,
	};
	body.graph.nodes[body.root].scale = [scale_; 3];
	let (pos, quat) = pose_from_bones(bones, scale_);
	body.set_pose(&pos, &quat, 0, Some(closed));
	Some(body)
}

/// The dump's children lists in node order.
fn children(dump: &crate::trace::Dump, ids: &HashMap<u32, usize>) -> Vec<Vec<usize>> {
	let mut out = vec![vec![]; dump.nodes.len()];
	for (i, n) in dump.nodes.iter().enumerate() {
		if let Some(p) = n.parent.and_then(|p| ids.get(&p)) {
			out[*p].push(i);
		}
	}
	out
}

fn subtree(kids: &[Vec<usize>], root: usize) -> Vec<usize> {
	let mut out = vec![];
	let mut stack = vec![root];
	while let Some(i) = stack.pop() {
		out.push(i);
		for &c in kids[i].iter().rev() {
			stack.push(c);
		}
	}
	out
}

/// A geometry's positions from the run's blobs.
pub fn positions(cap: &crate::trace::Capture, uuid: &str) -> Option<Vec<f64>> {
	cap.geometry(uuid)?.attribute("position")?.data.values(&cap.run).ok()
}

/// The module against the JS original's records (see the head of the file).
pub fn check(inputs: &crate::cases::Inputs) -> Vec<CaseResult> {
	let sk = match skeleton("x-bot-tpose") {
		Ok(s) => s,
		Err(e) => return vec![CaseResult::differs("skin_pose", e)],
	};
	each_capture(inputs, &|cap| {
		let Some(dump) = &cap.dump else { return vec![] };
		let ids = by_id(dump);
		let kids = children(dump, &ids);
		let mut out = vec![];
		for rig in dump_rigs(dump) {
			let label = format!("{}/{} {}", cap.doc, cap.name, rig.owner);
			// the look root: tagged with the character, not under a node of the same character, with no bone under it
			let root = dump.nodes.iter().enumerate().find(|(i, n)| {
				let mine = matches!(&n.owner, crate::trace::Owner::Character(v) if v.as_str() == Some(rig.owner.as_str()));
				let parent_mine = n.parent.and_then(|p| ids.get(&p)).map(|&p| matches!(&dump.nodes[p].owner, crate::trace::Owner::Character(v) if v.as_str() == Some(rig.owner.as_str()))).unwrap_or(false);
				mine && !parent_mine && n.rec.raw.path(&["userData", "characterPick"]).is_some() && !subtree(&kids, *i).iter().any(|&k| dump.nodes[k].kind == "Bone")
			});
			let Some((root, _)) = root else {
				out.push(CaseResult::differs(label, "no look over this rig in the dump"));
				continue;
			};
			// the bones in traversal order, named by the skeleton (rig JSON order)
			let order: HashMap<u32, usize> = rig.bones.iter().enumerate().map(|(i, id)| (*id, i)).collect();
			let traversal: Vec<usize> = dump.nodes.iter().filter(|n| n.kind == "Bone").filter_map(|n| order.get(&n.id).copied()).collect();
			let names: Vec<String> = traversal.iter().map(|&i| sk.names[i].clone()).collect();
			let world_of = |k: usize| dump.nodes[ids[&rig.bones[traversal[k]]]].matrix_world;
			let bones: Vec<Option<M4>> = joint_bones(&names).iter().map(|b| b.map(world_of)).collect();
			let fingers = finger_bones(&names);
			let finger_local = fingers.map(|f| f.map(|k| local_of(dump, &ids, ids[&rig.bones[traversal[k]]]).1));
			let closed = hands_closed(finger_local);
			let (_, _, s) = local_of(dump, &ids, root);
			let scale_ = s[0];
			let parent_world = dump.nodes[root].parent.and_then(|p| ids.get(&p)).map(|&p| dump.nodes[p].matrix_world).unwrap_or(IDENTITY);
			// which look: the launch's, or the slab where the character is a slab
			let js_nodes = subtree(&kids, root);
			let one_box = kids[root].len() == 1 && dump.nodes[kids[root][0]].kind == "Mesh" && kids[kids[root][0]].is_empty();
			let name = if one_box && cap.look != "slab-core" { "slab" } else { cap.look.as_str() };
			let Some(body) = posed_look(name, None, None, &bones, scale_, closed) else {
				out.push(CaseResult::differs(label, format!("look {name} not built")));
				continue;
			};
			let world = body.graph.world(body.root, Some(&parent_world));
			let mine = body.graph.traverse(body.root);
			if mine.len() != js_nodes.len() {
				out.push(CaseResult::differs(label, format!("{name}: {} nodes vs {}", js_nodes.len(), mine.len())));
				continue;
			}
			// the character's size: the diagonal of its drawn vertices (at least 1 m)
			let mut js_world: Vec<Option<Vec<[f64; 3]>>> = vec![];
			let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
			for &k in &js_nodes {
				let n = &dump.nodes[k];
				let w = n.geometry.as_ref().and_then(|g| positions(cap, g)).map(|p| p.chunks(3).map(|c| apply_m4([c[0], c[1], c[2]], &n.matrix_world)).collect::<Vec<_>>());
				if let Some(w) = &w {
					for v in w {
						for a in 0..3 {
							lo[a] = lo[a].min(v[a]);
							hi[a] = hi[a].max(v[a]);
						}
					}
				}
				js_world.push(w);
			}
			let size = 1f64.max(m::sqrt((0..3).map(|a| (hi[a] - lo[a]).powi(2)).sum::<f64>()));
			let tol = 1e-5 * size;
			let mut why = None;
			let mut worst = 0f64;
			for (t, (&k, &i)) in js_nodes.iter().zip(&mine).enumerate() {
				let (jn, n) = (&dump.nodes[k], &body.graph.nodes[i]);
				if jn.kind != n.kind.name() {
					why = Some(format!("{name} node {t}: {} vs {}", jn.kind, n.kind.name()));
					break;
				}
				// a finish look (toon, plain) draws the set's own lines itself and hides them in the dumped colour draw
				// (stage-finish.js render): there every line of the look is expected hidden
				let finish_lines = matches!(cap.finish.as_deref(), Some("toon") | Some("plain")) && cap.pass.is_none();
				// ... but setPose runs inside that draw (followBones on the matrix update) and shows a hand shape's lines
				// again (visible = !closed), so a hand's lines keep the pose's visibility
				let expect = n.visible && !(finish_lines && n.hand.is_none() && matches!(n.kind, crate::looks::Kind::LineSegments | crate::looks::Kind::Line));
				if jn.visible != expect {
					why = Some(format!("{name} node {t} ({}): visible {} vs {}", jn.kind, jn.visible, expect));
					break;
				}
				let (Some(jw), Some(gi)) = (&js_world[t], n.geometry) else { continue };
				let geo = &body.graph.geometries[gi];
				if jw.len() != geo.count() {
					why = Some(format!("{name} node {t}: {} vertices vs {}", jw.len(), geo.count()));
					break;
				}
				for (v, a) in jw.iter().enumerate() {
					let b = apply_m4(geo.point(v), &world[i]);
					for c in 0..3 {
						worst = worst.max((a[c] - b[c]).abs());
					}
					if (0..3).any(|c| (a[c] - b[c]).abs() > tol) {
						why = Some(format!("{name} node {t} vertex {v}: {a:?} vs {b:?}"));
						break;
					}
				}
				if why.is_some() {
					break;
				}
			}
			out.push(match why {
				None => CaseResult::same(label),
				Some(w) => CaseResult::differs(label, format!("{w} (size {size:.3})")),
			});
		}
		out
	})
}
