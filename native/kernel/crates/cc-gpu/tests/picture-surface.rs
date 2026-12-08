//! Lane picture-surface on its own (no corpus needed): the PMREM filter's properties, the surface look's params, the
//! glow fragment, the lit program on a lit draw list.
use cc_gpu::pmrem;

#[test]
fn pmrem_constant_map_stays_constant() {
	let (w, h) = (128u32, 64u32);
	let c = [0.25f32, 0.5, 1.5];
	let px: Vec<f32> = (0..w * h).flat_map(|_| [c[0], c[1], c[2], 1.0]).collect();
	let p = pmrem::from_equirect(w, h, &px);
	assert_eq!((p.size, p.levels, p.width), (256, 6, 768));
	let mut worst = (0f32, (0, 0, 0, 0));
	for (l, f, x, y, t) in p.texels() {
		let e = (0..3).map(|k| ((t[k] - c[k]) / c[k]).abs()).fold(0f32, f32::max);
		if e > worst.0 {
			worst = (e, (l, f, x, y));
		}
	}
	assert!(worst.0 < 2e-3, "largest relative error {} at level, face, x, y {:?}", worst.0, worst.1);
}
