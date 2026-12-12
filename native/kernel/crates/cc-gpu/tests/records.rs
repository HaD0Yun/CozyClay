//! The JS run's records read whole (map file): every capture of `CC_PICTURE_JS` loads, every drawn node's geometry
//! and materials are in it, every blob it names is on disk with the length it says, and every reference PNG is there.
//!   CC_PICTURE_CORPUS=<corpus> CC_PICTURE_JS=<js run> cargo test -j 2 -p cc-gpu --test records -- --nocapture
use cc_gpu::cases::Inputs;
use cc_gpu::trace::Blob;

fn element_size(array: &str) -> usize {
	match array {
		"Float64Array" => 8,
		"Float32Array" | "Uint32Array" | "Int32Array" => 4,
		"Uint16Array" | "Int16Array" => 2,
		_ => 1,
	}
}

#[test]
fn every_record_reads() {
	let Some(inputs) = Inputs::from_env() else {
		eprintln!("records: skipped (CC_PICTURE_CORPUS and CC_PICTURE_JS are not both set)");
		return;
	};
	let (mut captures, mut nodes, mut drawn, mut blobs, mut problems) = (0, 0, 0, 0, Vec::new());
	let mut check_blob = |b: &Blob, what: &str, problems: &mut Vec<String>| {
		blobs += 1;
		match b.bytes(&inputs.js) {
			Ok(bytes) if bytes.len() == b.length * element_size(&b.array) => {}
			Ok(bytes) => problems.push(format!("{what}: blob {} holds {} bytes for {} x {}", b.hash, bytes.len(), b.length, b.array)),
			Err(e) => problems.push(format!("{what}: blob {}: {e}", b.hash)),
		}
	};
	for (doc, name) in inputs.captures() {
		let c = match inputs.capture(&doc, &name) {
			Ok(c) => c,
			Err(e) => {
				problems.push(e);
				continue;
			}
		};
		captures += 1;
		if !c.png.exists() {
			problems.push(format!("{doc}/{name}: no PNG"));
		}
		let Some(d) = &c.dump else {
			problems.push(format!("{doc}/{name}: no scene draw recorded"));
			continue;
		};
		for n in &d.nodes {
			nodes += 1;
			let Some(g) = &n.geometry else { continue };
			drawn += 1;
			match c.geometry(g) {
				Some(geo) => {
					for (k, a) in &geo.attributes {
						check_blob(&a.data, &format!("{doc}/{name} node {} {k}", n.id), &mut problems);
					}
					if let Some(i) = &geo.index {
						check_blob(i, &format!("{doc}/{name} node {} index", n.id), &mut problems);
					}
				}
				None => problems.push(format!("{doc}/{name} node {}: geometry {g} missing", n.id)),
			}
			for m in &n.materials {
				if c.material(m).is_none() {
					problems.push(format!("{doc}/{name} node {}: material {m} missing", n.id));
				}
			}
		}
		for call in &c.calls {
			for r in [&call.read, &call.read_depth].into_iter().flatten() {
				check_blob(&r.pixels, &format!("{doc}/{name} call {} read-back", call.index), &mut problems);
			}
		}
	}
	println!("records: {captures} captures, {nodes} nodes, {drawn} drawn, {blobs} blobs; {} problems", problems.len());
	for p in problems.iter().take(12) {
		println!("  {p}");
	}
	assert!(captures > 0, "no capture in the run");
	assert!(problems.is_empty());
}
