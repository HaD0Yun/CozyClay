//! Which part of the picture's list makes a frame differ from the JS: the capture drawn from the document (`mine`),
//! the JS's own recorded draw read by cc-gpu (`js`, `from_trace`), and the first with one part taken from the second:
//! the lights, the look, the screen passes, the extras, every item's material (`all`), only the polygon offsets, or
//! the materials of one kind, an item matched by its mesh's size and topology and its place. Writes
//! <out>/<variant>/<doc>/<name>.png, so `compare.mjs <js run> <out>/<variant>` measures each (PORT-FULL.md line 4).
//! SWAP_ONLY=a,b draws only those variants; SWAP_LIGHTS=1 or SWAP_PASSES=1 prints both lists' lights or passes.
//!
//!   cargo run -j 2 --release -p cc-cli --example picture-swap -- <picture corpus> <js run> <doc> <name> <out dir>
use cc_doc::json;
use cc_gpu::frame::*;
use cc_viewport::picture::{picture_draw, Picture, View};

fn key(l: &DrawList, it: &Item) -> (usize, String, [i64; 3]) {
	let t = it.transform;
	let m = &l.meshes[it.mesh.0 as usize];
	(m.positions.len(), format!("{:?}", m.topology), [(t[12] * 1000.0).round() as i64, (t[13] * 1000.0).round() as i64, (t[14] * 1000.0).round() as i64])
}

fn kind(m: &Material) -> String {
	match m {
		Material::Program { program, .. } => program.clone(),
		other => format!("{:?}", std::mem::discriminant(other)),
	}
}

fn base_of(m: &mut Material) -> Option<&mut MaterialBase> {
	match m {
		Material::Standard { base, .. } | Material::Physical { base, .. } | Material::Basic { base, .. } | Material::Normal { base, .. } | Material::Program { base, .. } | Material::Line { base, .. } => Some(base),
		#[allow(unreachable_patterns)]
		_ => None,
	}
}

/// `mine` with the material of each shown item that `pick` chooses replaced by the JS item's (whole, or only its
/// polygon offset when `offset_only`).
fn swapped(mine: &DrawList, js: &DrawList, pick: &dyn Fn(&Material) -> bool, offset_only: bool) -> (DrawList, u32) {
	let mut out = mine.clone();
	let mut used = vec![false; js.items.len()];
	let mut n = 0;
	for i in 0..out.items.len() {
		let it = out.items[i].clone();
		if !it.visible || it.layer == Layer::ViewOnly || it.materials.is_empty() {
			continue;
		}
		if !pick(&mine.materials[it.materials[0].0 as usize]) || (offset_only && mine.meshes[it.mesh.0 as usize].topology != Some(Topology::Triangles)) {
			continue;
		}
		let k = key(mine, &it);
		let Some(j) = (0..js.items.len()).find(|&j| !used[j] && js.items[j].visible && key(js, &js.items[j]) == k) else { continue };
		used[j] = true;
		let jm = js.materials[js.items[j].materials[0].0 as usize].clone();
		if offset_only {
			let mut m = mine.materials[it.materials[0].0 as usize].clone();
			let mut jm = jm;
			if let (Some(b), Some(jb)) = (base_of(&mut m), base_of(&mut jm)) {
				b.polygon_offset = jb.polygon_offset;
			}
			out.materials.push(m);
		} else {
			out.materials.push(jm);
		}
		out.items[i].materials = vec![MaterialId((out.materials.len() - 1) as u32)];
		n += 1;
	}
	(out, n)
}

fn main() {
	let a: Vec<String> = std::env::args().skip(1).collect();
	let (corpus, js, id, name, out) = (&a[0], std::path::Path::new(&a[1]), &a[2], &a[3], std::path::Path::new(&a[4]));
	let doc = json::parse(&std::fs::read_to_string(format!("{corpus}/docs/{id}.json")).unwrap()).unwrap();
	let cap = cc_gpu::trace::Capture::load(js, id, name).unwrap();
	let (jl, _) = cc_gpu::from_trace::draw_list(&cap).unwrap();
	let frame: u32 = name.rsplit("-f").next().unwrap().parse().unwrap();
	let pic = |view| Picture { frame, view, width: 1920, height: 1080, toon: !name.starts_with("off") };
	let (ml, _) = picture_draw(&doc, &pic(View::Shot(None))).or_else(|_| picture_draw(&doc, &pic(View::Timeline))).map_err(|e| e.message().to_string()).unwrap();
	let mut kinds: Vec<String> = ml.items.iter().filter(|i| i.visible && !i.materials.is_empty()).map(|i| kind(&ml.materials[i.materials[0].0 as usize])).collect();
	kinds.sort();
	kinds.dedup();
	if std::env::var("SWAP_LIGHTS").is_ok() {
		for l in &ml.lights {
			println!("mine {l:?}");
		}
		for l in &jl.lights {
			println!("js   {l:?}");
		}
		return;
	}
	let mut variants: Vec<(String, DrawList)> = vec![("mine".into(), ml.clone()), ("js".into(), jl.clone())];
	let (all, n) = swapped(&ml, &jl, &|_| true, false);
	eprintln!("all: {n} items");
	variants.push(("all".into(), all));
	let (off, n) = swapped(&ml, &jl, &|_| true, true);
	eprintln!("offset: {n} items");
	variants.push(("offset".into(), off));
	let mut l = ml.clone();
	l.lights = jl.lights.clone();
	variants.push(("lights".into(), l));
	let mut l = ml.clone();
	l.look = jl.look.clone();
	variants.push(("look".into(), l));
	let flip = |key: &str| {
		let mut l = ml.clone();
		for p in l.look.passes.iter_mut().filter(|p| p.program == "stage-finish.js") {
			for (k, v) in p.params.iter_mut() {
				if k == key {
					*v = Param::Bool(true);
				}
			}
		}
		l
	};
	variants.push(("outlines".into(), flip("outlines")));
	let mut l = flip("beauty");
	if let Some(pl) = cc_gpu::finish::pass_look(&l.look.passes) {
		l.look.tone_mapping = pl.look.tone;
		l.look.exposure *= pl.look.exposure;
	}
	variants.push(("beauty".into(), l));
	let mut l = ml.clone();
	l.look.passes = jl.look.passes.clone();
	variants.push(("passes".into(), l));
	if std::env::var("SWAP_PASSES").is_ok() {
		println!("mine {:?}", ml.look.passes);
		println!("js   {:?}", jl.look.passes);
	}
	let mut l = ml.clone();
	l.ext = jl.ext.clone();
	variants.push(("ext".into(), l));
	for k in &kinds {
		let kk = k.clone();
		let (l, n) = swapped(&ml, &jl, &move |m| kind(m) == kk, false);
		eprintln!("{k}: {n} items");
		variants.push((k.replace(|c: char| !c.is_ascii_alphanumeric(), "_"), l));
	}
	let only: Option<String> = std::env::var("SWAP_ONLY").ok();
	for (v, list) in variants {
		if only.as_deref().is_some_and(|o| !o.split(',').any(|x| x == v)) {
			continue;
		}
		let rgba = cc_cli::pictures::with_renderer(|r| r.render(&list, Target { width: 1920, height: 1080 }, Output::Color).map_err(|e| cc_doc::KernelError::new(cc_doc::ErrorCode::Io, e.0))).unwrap().rgba;
		let png = cc_kernel::encode_png(&cc_kernel::Image { width: 1920, height: 1080, rgba });
		let dir = out.join(&v).join(id);
		std::fs::create_dir_all(&dir).unwrap();
		std::fs::write(dir.join(format!("{name}.png")), png).unwrap();
	}
}
