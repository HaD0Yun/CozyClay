//! `src/sculpt-noise.js` (map, shared): seeds per part, a seeded random stream and 3D gradient noise (fBm), the
//! same numbers in every port. Integer steps follow JS `Math.imul`, `>>>` and `^` on int32/uint32.

/// `SCULPT_MIRROR_SUFFIX` (src/sculpt-recipe.js), the suffix a mirrored copy's id gets.
pub const SCULPT_MIRROR_SUFFIX: &str = ".mirror";

/// `isMirrorCopy(part)` by the part's id.
pub fn is_mirror_copy(id: &str) -> bool {
	id.ends_with(SCULPT_MIRROR_SUFFIX)
}

/// JS `ToInt32` of a number (`x | 0`).
pub fn to_int32(x: f64) -> i32 {
	if !x.is_finite() {
		return 0;
	}
	let t = x.trunc();
	let m = t.rem_euclid(4294967296.0);
	(m as u64 as u32) as i32
}

/// JS `ToUint32` of a number (`x >>> 0`).
pub fn to_uint32(x: f64) -> u32 {
	to_int32(x) as u32
}

/// `Math.imul(a, b)` on numbers.
fn imul(a: f64, b: f64) -> i32 {
	to_int32(a).wrapping_mul(to_int32(b))
}

fn mix(value: f64) -> u32 {
	// h = Math.imul(value ^ (value >>> 16), 0x7feb352d)
	let v = to_int32(value);
	let h = (v ^ ((to_uint32(value) >> 16) as i32)).wrapping_mul(0x7feb352d);
	let h = (h ^ ((h as u32 >> 15) as i32)).wrapping_mul(0x846ca68bu32 as i32);
	(h ^ ((h as u32 >> 16) as i32)) as u32
}

const WORD_SEED_SPACE: &str = "고양이우체부는비오는날에만편지를접는다";

/// `wordSeed(word)`: FNV-1a over the UTF-8 of the space, a NUL and the word, mixed. The JS normalizes the word to
/// NFC first; this port takes the word as given (identical for text already in NFC, as JSON text from a model
/// almost always is; see PORT-shapes.md, "Ported as it is").
fn word_seed(word: &str) -> u32 {
	let mut hash: i32 = 0x811c9dc5u32 as i32;
	let text = format!("{WORD_SEED_SPACE}\u{0}{word}");
	for byte in text.bytes() {
		hash = (hash ^ byte as i32).wrapping_mul(0x01000193);
	}
	mix(hash as u32 as f64)
}

/// A recipe seed: a number, or a word (`typeof seed === "string"`).
#[derive(Clone, Debug, PartialEq)]
pub enum Seed {
	Num(f64),
	Word(String),
}

/// `partSeed(part, seed, stream = 0)`: the part's id (a mirror copy's source id) hashed by UTF-16 code units, mixed
/// with the seed and stream.
pub fn part_seed(id: &str, seed: &Seed, stream: f64) -> u32 {
	let id = if is_mirror_copy(id) { &id[..id.len() - SCULPT_MIRROR_SUFFIX.len()] } else { id };
	let mut hash: i32 = 0x811c9dc5u32 as i32;
	for unit in id.encode_utf16() {
		hash = (hash ^ unit as i32).wrapping_mul(0x01000193);
	}
	let value = match seed {
		Seed::Word(w) => word_seed(w) as f64,
		Seed::Num(n) => *n,
	};
	// mix(hash ^ Math.imul(value + stream + 1, 0x9e3779b1))
	let x = hash ^ imul(value + stream + 1.0, 0x9e3779b1u32 as f64);
	mix(x as f64)
}

/// `seededRandom(seed)`: the stream of numbers in [0, 1) the JS closure returns, one per call.
#[derive(Clone, Debug)]
pub struct SeededRandom {
	state: u32,
}

impl SeededRandom {
	pub fn new(seed: f64) -> SeededRandom {
		SeededRandom { state: to_uint32(seed) }
	}
	pub fn next(&mut self) -> f64 {
		self.state = self.state.wrapping_add(0x6d2b79f5);
		let s = self.state as i32;
		let mut t = (s ^ ((self.state >> 15) as i32)).wrapping_mul((self.state | 1) as i32);
		t ^= t.wrapping_add((t ^ ((t as u32 >> 7) as i32)).wrapping_mul(t | 61));
		((t ^ ((t as u32 >> 14) as i32)) as u32) as f64 / 4294967296.0
	}
}

const GRADIENTS: [f64; 36] = [
	1.0, 1.0, 0.0, -1.0, 1.0, 0.0, 1.0, -1.0, 0.0, -1.0, -1.0, 0.0, 1.0, 0.0, 1.0, -1.0, 0.0, 1.0, 1.0, 0.0, -1.0, -1.0, 0.0, -1.0, 0.0, 1.0, 1.0, 0.0, -1.0, 1.0,
	0.0, 1.0, -1.0, 0.0, -1.0, -1.0,
];

fn fade(t: f64) -> f64 {
	t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
	a + (b - a) * t
}

fn noise3(x: f64, y: f64, z: f64, seed: f64) -> f64 {
	let (ix, iy, iz) = (x.floor(), y.floor(), z.floor());
	let (fx, fy, fz) = (x - ix, y - iy, z - iz);
	let corner = |dx: f64, dy: f64, dz: f64| {
		let h = imul(ix + dx, 0x8da6b343u32 as f64) ^ imul(iy + dy, 0xd8163841u32 as f64) ^ imul(iz + dz, 0xcb1ab31fu32 as f64) ^ to_int32(seed);
		let g = (mix(h as f64) % 12) as usize * 3;
		GRADIENTS[g] * (fx - dx) + GRADIENTS[g + 1] * (fy - dy) + GRADIENTS[g + 2] * (fz - dz)
	};
	let (u, v, w) = (fade(fx), fade(fy), fade(fz));
	lerp(
		lerp(lerp(corner(0.0, 0.0, 0.0), corner(1.0, 0.0, 0.0), u), lerp(corner(0.0, 1.0, 0.0), corner(1.0, 1.0, 0.0), u), v),
		lerp(lerp(corner(0.0, 0.0, 1.0), corner(1.0, 0.0, 1.0), u), lerp(corner(0.0, 1.0, 1.0), corner(1.0, 1.0, 1.0), u), v),
		w,
	)
}

/// `fbm3(x, y, z, seed)`: four octaves of noise3, halving amplitude and doubling frequency, over 1.875.
pub fn fbm3(x: f64, y: f64, z: f64, seed: f64) -> f64 {
	let mut sum = 0.0;
	let (mut amplitude, mut frequency) = (1.0, 1.0);
	for octave in 0..4 {
		sum += amplitude * noise3(x * frequency, y * frequency, z * frequency, seed + octave as f64);
		amplitude /= 2.0;
		frequency *= 2.0;
	}
	sum / 1.875
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The patterns test/verify-sculpt-word-seed.mjs pinned on the JS `partSeed`: whole-number seeds keep the patterns
	/// they drew before words were allowed, and a word draws one fixed pattern.
	#[test]
	fn part_seeds_keep_their_pinned_patterns() {
		let n = |seed: f64, stream: f64| part_seed("leaf", &Seed::Num(seed), stream);
		assert_eq!([n(0.0, 0.0), n(0.0, 1.0), n(14.0, 0.0), n(3.0, 7.0), n(999999.0, 0.0)], [844673249, 3530840228, 1176436651, 1452560018, 1132586141]);
		let w = |id: &str, word: &str| part_seed(id, &Seed::Word(word.into()), 0.0);
		assert_eq!([w("leaf", "by the door"), w("leaf", "leaves in the sea wind"), w("leaf", "jars on the left shelf")], [2801885126, 453973096, 3519516116]);
		assert_ne!(w("leaf", "by the door"), w("stem", "by the door"));
		assert_eq!(w("leaf.mirror", "by the door"), w("leaf", "by the door"));
	}
}
