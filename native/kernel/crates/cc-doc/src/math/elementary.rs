//! The JS engine's own sine, cosine, tangent, their inverses, `exp` and `log`: the classic freely distributable
//! math library's algorithms, written out again in Rust so that every result is the JS engine's to the last bit.
//!
//! The JS engine is a C++ build of these routines. Its compiler fuses a product and a sum written in one
//! expression into one fused multiply-add (one rounding instead of two). Each such fused step of the engine's build
//! is written here as `fma`, the others as separate operations, in the original's order; the measure is a
//! comparison with the engine's results on recorded and generated arguments (`tests/math_js.rs`).
//! `fma`, `sqrt`, `floor` and `+ - * /` are exact IEEE operations, so the same bits come out natively and in WASM.
//!
//! The original routines carry this notice, kept as their licence asks:
//!
//! ====================================================
//! Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
//!
//! Developed at SunPro, a Sun Microsystems, Inc. business.
//! Permission to use, copy, modify, and distribute this
//! software is freely granted, provided that this notice
//! is preserved.
//! ====================================================
//!
//! (`exp`: Copyright (C) 2004 by Sun Microsystems, Inc., the same terms.)

#![allow(clippy::excessive_precision, clippy::unreadable_literal)]

/// One fused multiply-add, `a * b + c` with one rounding.
#[inline(always)]
fn fma(a: f64, b: f64, c: f64) -> f64 {
	a.mul_add(b, c)
}
#[inline(always)]
fn hi(x: f64) -> i32 {
	(x.to_bits() >> 32) as i32
}
#[inline(always)]
fn lo(x: f64) -> u32 {
	x.to_bits() as u32
}
#[inline(always)]
fn from_words(hi: u32, lo: u32) -> f64 {
	f64::from_bits(((hi as u64) << 32) | lo as u64)
}
#[inline(always)]
fn with_hi(x: f64, hi: u32) -> f64 {
	from_words(hi, lo(x))
}
#[inline(always)]
fn low_cleared(x: f64) -> f64 {
	f64::from_bits(x.to_bits() & 0xffff_ffff_0000_0000)
}
/// `x * 2^n`, exact as long as the result is a normal number (the only use here).
fn scalbn(x: f64, n: i32) -> f64 {
	libm::scalbn(x, n)
}

// ---- argument reduction: x - n pi/2 ----

const TWO_OVER_PI: [i32; 66] = [
	0xA2F983, 0x6E4E44, 0x1529FC, 0x2757D1, 0xF534DD, 0xC0DB62, 0x95993C, 0x439041, 0xFE5163, 0xABDEBB, 0xC561B7,
	0x246E3A, 0x424DD2, 0xE00649, 0x2EEA09, 0xD1921C, 0xFE1DEB, 0x1CB129, 0xA73EE8, 0x8235F5, 0x2EBB44, 0x84E99C,
	0x7026B4, 0x5F7E41, 0x3991D6, 0x398353, 0x39F49C, 0x845F8B, 0xBDF928, 0x3B1FF8, 0x97FFDE, 0x05980F, 0xEF2F11,
	0x8B5A0A, 0x6D1F6D, 0x367ECF, 0x27CB09, 0xB74F46, 0x3F669E, 0x5FEA2D, 0x7527BA, 0xC7EBE5, 0xF17B3D, 0x0739F7,
	0x8A5292, 0xEA6BFB, 0x5FB11F, 0x8D5D08, 0x560330, 0x46FC7B, 0x6BABF0, 0xCFBC20, 0x9AF436, 0x1DA9E3, 0x91615E,
	0xE61B08, 0x659985, 0x5F14A0, 0x68408D, 0xFFD880, 0x4D7327, 0x310606, 0x1556CA, 0x73A8C9, 0x60E27B, 0xC08C6B,
];
const NPIO2_HW: [i32; 32] = [
	0x3FF921FB, 0x400921FB, 0x4012D97C, 0x401921FB, 0x401F6A7A, 0x4022D97C, 0x4025FDBB, 0x402921FB, 0x402C463A,
	0x402F6A7A, 0x4031475C, 0x4032D97C, 0x40346B9C, 0x4035FDBB, 0x40378FDB, 0x403921FB, 0x403AB41B, 0x403C463A,
	0x403DD85A, 0x403F6A7A, 0x40407E4C, 0x4041475C, 0x4042106C, 0x4042D97C, 0x4043A28C, 0x40446B9C, 0x404534AC,
	0x4045FDBB, 0x4046C6CB, 0x40478FDB, 0x404858EB, 0x404921FB,
];
const PIO2: [f64; 8] = [
	1.57079625129699707031e+00, // 0x3FF921FB, 0x40000000
	7.54978941586159635335e-08, // 0x3E74442D, 0x00000000
	5.39030252995776476554e-15, // 0x3CF84698, 0x80000000
	3.28200341580791294123e-22, // 0x3B78CC51, 0x60000000
	1.27065575308067607349e-29, // 0x39F01B83, 0x80000000
	1.22933308981111328932e-36, // 0x387A2520, 0x40000000
	2.73370053816464559624e-44, // 0x36E38222, 0x80000000
	2.16741683877804819444e-51, // 0x3569F31D, 0x00000000
];
const TWO24: f64 = 1.67772160000000000000e+07;
const TWON24: f64 = 5.96046447753906250000e-08;

/// The reduction of a large argument: x (as 24-bit pieces) times 2/pi, the fraction to 2 doubles in `y`.
fn kernel_rem_pio2(x: &[f64], y: &mut [f64; 2], e0: i32, nx: usize) -> i32 {
	const JK: usize = 4; // init_jk[prec = 2]
	let jp = JK;
	let jx = nx as i32 - 1;
	let mut jv = (e0 - 3) / 24;
	if jv < 0 {
		jv = 0;
	}
	let mut q0 = e0 - 24 * (jv + 1);
	let mut iq = [0i32; 20];
	let mut f = [0.0f64; 20];
	let mut fq = [0.0f64; 20];
	let mut q = [0.0f64; 20];

	let mut j = jv - jx;
	let m = jx + JK as i32;
	for i in 0..=m as usize {
		f[i] = if j < 0 { 0.0 } else { TWO_OVER_PI[j as usize] as f64 };
		j += 1;
	}
	for i in 0..=JK {
		let mut fw = 0.0;
		for j in 0..=jx as usize {
			fw = fma(x[j], f[jx as usize + i - j], fw);
		}
		q[i] = fw;
	}
	let mut jz = JK;
	let mut z;
	let mut n;
	let mut ih;
	loop {
		// distill q[] into iq[] reversingly
		z = q[jz];
		let mut i = 0usize;
		let mut j = jz;
		while j > 0 {
			let fw = ((TWON24 * z) as i32) as f64;
			iq[i] = fma(-TWO24, fw, z) as i32;
			z = q[j - 1] + fw;
			i += 1;
			j -= 1;
		}
		// the integer part n
		z = scalbn(z, q0);
		z = fma(-8.0, (z * 0.125).floor(), z);
		n = z as i32;
		z -= n as f64;
		ih = 0;
		if q0 > 0 {
			// need iq[jz-1] to find n
			let i = iq[jz - 1] >> (24 - q0);
			n += i;
			iq[jz - 1] -= i << (24 - q0);
			ih = iq[jz - 1] >> (23 - q0);
		} else if q0 == 0 {
			ih = iq[jz - 1] >> 23;
		} else if z >= 0.5 {
			ih = 2;
		}
		if ih > 0 {
			// q > 0.5
			n += 1;
			let mut carry = 0;
			for item in iq.iter_mut().take(jz) {
				let j = *item;
				if carry == 0 {
					if j != 0 {
						carry = 1;
						*item = 0x1000000 - j;
					}
				} else {
					*item = 0xffffff - j;
				}
			}
			if q0 > 0 {
				// rare case: chance is 1 in 12
				match q0 {
					1 => iq[jz - 1] &= 0x7fffff,
					2 => iq[jz - 1] &= 0x3fffff,
					_ => {}
				}
			}
			if ih == 2 {
				z = 1.0 - z;
				if carry != 0 {
					z -= scalbn(1.0, q0);
				}
			}
		}
		// check if recomputation is needed
		if z == 0.0 {
			let mut j = 0;
			let mut i = jz as i32 - 1;
			while i >= JK as i32 {
				j |= iq[i as usize];
				i -= 1;
			}
			if j == 0 {
				// need recomputation
				let mut k = 1usize;
				while iq[JK - k] == 0 {
					k += 1; // k = the number of terms needed
				}
				for i in jz + 1..=jz + k {
					// add q[jz+1] to q[jz+k]
					f[jx as usize + i] = TWO_OVER_PI[jv as usize + i] as f64;
					let mut fw = 0.0;
					for j in 0..=jx as usize {
						fw = fma(x[j], f[jx as usize + i - j], fw);
					}
					q[i] = fw;
				}
				jz += k;
				continue;
			}
		}
		break;
	}
	// chop off zero terms
	if z == 0.0 {
		jz -= 1;
		q0 -= 24;
		while iq[jz] == 0 {
			jz -= 1;
			q0 -= 24;
		}
	} else {
		// break z into 24-bit pieces if necessary
		z = scalbn(z, -q0);
		if z >= TWO24 {
			let fw = ((TWON24 * z) as i32) as f64;
			iq[jz] = fma(-TWO24, fw, z) as i32;
			jz += 1;
			q0 += 24;
			iq[jz] = fw as i32;
		} else {
			iq[jz] = z as i32;
		}
	}
	// convert integer "bit" chunk to floating-point value
	let mut fw = scalbn(1.0, q0);
	let mut i = jz as i32;
	while i >= 0 {
		q[i as usize] = fw * iq[i as usize] as f64;
		fw *= TWON24;
		i -= 1;
	}
	// compute PIo2[0,...,jp]*q[jz,...,0]
	let mut i = jz as i32;
	while i >= 0 {
		let mut fw = 0.0;
		let mut k = 0usize;
		while k <= jp && k as i32 <= jz as i32 - i {
			fw = fma(PIO2[k], q[i as usize + k], fw);
			k += 1;
		}
		fq[(jz as i32 - i) as usize] = fw;
		i -= 1;
	}
	// compress fq[] into y[]
	let mut fw = 0.0;
	let mut i = jz as i32;
	while i >= 0 {
		fw += fq[i as usize];
		i -= 1;
	}
	y[0] = if ih == 0 { fw } else { -fw };
	let mut fw = fq[0] - fw;
	for item in fq.iter().take(jz + 1).skip(1) {
		fw += item;
	}
	y[1] = if ih == 0 { fw } else { -fw };
	n & 7
}

const INVPIO2: f64 = 6.36619772367581382433e-01; // 0x3FE45F30, 0x6DC9C883
const PIO2_1: f64 = 1.57079632673412561417e+00; // 0x3FF921FB, 0x54400000
const PIO2_1T: f64 = 6.07710050650619224932e-11; // 0x3DD0B461, 0x1A626331
const PIO2_2: f64 = 6.07710050630396597660e-11; // 0x3DD0B461, 0x1A600000
const PIO2_2T: f64 = 2.02226624879595063154e-21; // 0x3BA3198A, 0x2E037073
const PIO2_3: f64 = 2.02226624871116645580e-21; // 0x3BA3198A, 0x2E000000
const PIO2_3T: f64 = 8.47842766036889956997e-32; // 0x397B839A, 0x252049C1

/// x - n pi/2 as y[0] + y[1]; returns n.
fn rem_pio2(x: f64, y: &mut [f64; 2]) -> i32 {
	let hx = hi(x);
	let ix = hx & 0x7fffffff;
	if ix <= 0x3fe921fb {
		// |x| ~<= pi/4, no need for reduction
		y[0] = x;
		y[1] = 0.0;
		return 0;
	}
	if ix < 0x4002d97c {
		// |x| < 3pi/4, special case with n = +-1
		if hx > 0 {
			let mut z = x - PIO2_1;
			if ix != 0x3ff921fb {
				// 33+53 bit pi is good enough
				y[0] = z - PIO2_1T;
				y[1] = (z - y[0]) - PIO2_1T;
			} else {
				// near pi/2, use 33+33+53 bit pi
				z -= PIO2_2;
				y[0] = z - PIO2_2T;
				y[1] = (z - y[0]) - PIO2_2T;
			}
			return 1;
		} else {
			// negative x
			let mut z = x + PIO2_1;
			if ix != 0x3ff921fb {
				y[0] = z + PIO2_1T;
				y[1] = (z - y[0]) + PIO2_1T;
			} else {
				z += PIO2_2;
				y[0] = z + PIO2_2T;
				y[1] = (z - y[0]) + PIO2_2T;
			}
			return -1;
		}
	}
	if ix <= 0x413921fb {
		// |x| ~<= 2^19 (pi/2), medium size
		let t = x.abs();
		let n = fma(t, INVPIO2, 0.5) as i32;
		let fnn = n as f64;
		let mut r = fma(-fnn, PIO2_1, t);
		let mut w = fnn * PIO2_1T; // 1st round good to 85 bit
		if n < 32 && ix != NPIO2_HW[(n - 1) as usize] {
			y[0] = r - w; // quick check no cancellation
		} else {
			let j = ix >> 20;
			y[0] = r - w;
			let i = j - ((hi(y[0]) >> 20) & 0x7ff);
			if i > 16 {
				// 2nd iteration needed, good to 118
				let t = r;
				w = fnn * PIO2_2;
				r = t - w;
				w = fma(fnn, PIO2_2T, -((t - r) - w));
				y[0] = r - w;
				let i = j - ((hi(y[0]) >> 20) & 0x7ff);
				if i > 49 {
					// 3rd iteration needed, 151 bits acc
					let t = r;
					w = fnn * PIO2_3;
					r = t - w;
					w = fma(fnn, PIO2_3T, -((t - r) - w));
					y[0] = r - w;
				}
			}
		}
		y[1] = (r - y[0]) - w;
		if hx < 0 {
			y[0] = -y[0];
			y[1] = -y[1];
			return -n;
		}
		return n;
	}
	// all other (large) arguments
	if ix >= 0x7ff00000 {
		// x is inf or NaN
		y[0] = x - x;
		y[1] = y[0];
		return 0;
	}
	// set z = scalbn(|x|, ilogb(x) - 23)
	let e0 = (ix >> 20) - 1046; // e0 = ilogb(z) - 23
	let mut z = from_words((ix - (e0 << 20)) as u32, lo(x));
	let mut tx = [0.0f64; 3];
	for item in tx.iter_mut().take(2) {
		*item = (z as i32) as f64;
		z = (z - *item) * TWO24;
	}
	tx[2] = z;
	let mut nx = 3;
	while tx[nx - 1] == 0.0 {
		nx -= 1; // skip zero terms
	}
	let n = kernel_rem_pio2(&tx, y, e0, nx);
	if hx < 0 {
		y[0] = -y[0];
		y[1] = -y[1];
		return -n;
	}
	n
}

// ---- kernels on [-pi/4, pi/4] ----

const S1: f64 = -1.66666666666666324348e-01; // 0xBFC55555, 0x55555549
const S2: f64 = 8.33333333332248946124e-03; // 0x3F811111, 0x1110F8A6
const S3: f64 = -1.98412698298579493134e-04; // 0xBF2A01A0, 0x19C161D5
const S4: f64 = 2.75573137070700676789e-06; // 0x3EC71DE3, 0x57B1FE7D
const S5: f64 = -2.50507602534068634195e-08; // 0xBE5AE5E6, 0x8A2B9CEB
const S6: f64 = 1.58969099521155010221e-10; // 0x3DE5D93A, 0x5ACFD57C

/// sin(x + y), |x| ~<= pi/4, y the tail of x; iy = 0 when y is 0.
fn kernel_sin(x: f64, y: f64, iy: i32) -> f64 {
	let ix = hi(x) & 0x7fffffff;
	if ix < 0x3e400000 && x as i32 == 0 {
		// |x| < 2^-27
		return x;
	}
	let z = x * x;
	let v = z * x;
	let r = fma(z, fma(z, fma(z, fma(z, S6, S5), S4), S3), S2);
	if iy == 0 {
		fma(v, fma(z, r, S1), x)
	} else {
		x - fma(-v, S1, fma(z, fma(0.5, y, -(v * r)), -y))
	}
}

const C1: f64 = 4.16666666666666019037e-02; // 0x3FA55555, 0x5555554C
const C2: f64 = -1.38888888888741095749e-03; // 0xBF56C16C, 0x16C15177
const C3: f64 = 2.48015872894767294178e-05; // 0x3EFA01A0, 0x19CB1590
const C4: f64 = -2.75573143513906633035e-07; // 0xBE927E4F, 0x809C52AD
const C5: f64 = 2.08757232129817482790e-09; // 0x3E21EE9E, 0xBDB4B1C4
const C6: f64 = -1.13596475577881948265e-11; // 0xBDA8FAE9, 0xBE8838D4

/// cos(x + y), |x| ~<= pi/4, y the tail of x.
fn kernel_cos(x: f64, y: f64) -> f64 {
	let ix = hi(x) & 0x7fffffff;
	if ix < 0x3e400000 && x as i32 == 0 {
		// |x| < 2^-27
		return 1.0;
	}
	let z = x * x;
	let r = z * fma(z, fma(z, fma(z, fma(z, fma(z, C6, C5), C4), C3), C2), C1);
	if ix < 0x3FD33333 {
		// |x| < 0.3
		1.0 - fma(z, 0.5, -fma(z, r, -(x * y)))
	} else {
		let qx = if ix > 0x3fe90000 {
			0.28125 // x > 0.78125
		} else {
			from_words((ix - 0x00200000) as u32, 0) // x/4
		};
		let hz = fma(z, 0.5, -qx);
		let a = 1.0 - qx;
		a - (hz - fma(z, r, -(x * y)))
	}
}

const T: [f64; 13] = [
	3.33333333333334091986e-01,  // 3FD55555, 55555563
	1.33333333333201242699e-01,  // 3FC11111, 1110FE7A
	5.39682539762260521377e-02,  // 3FABA1BA, 1BB341FE
	2.18694882948595424599e-02,  // 3F9664F4, 8406D637
	8.86323982359930005737e-03,  // 3F8226E3, E96E8493
	3.59207910759131235356e-03,  // 3F6D6D22, C9560328
	1.45620945432529025516e-03,  // 3F57DBC8, FEE08315
	5.88041240820264096874e-04,  // 3F4344D8, F2F26501
	2.46463134818469906812e-04,  // 3F3026F7, 1A8D1068
	7.81794442939557092300e-05,  // 3F147E88, A03792A6
	7.14072491382608190305e-05,  // 3F12B80F, 32F0A7E9
	-1.85586374855275456654e-05, // BEF375CB, DB605373
	2.59073051863633712884e-05,  // 3EFB2A70, 74BF7AD4
];
const PIO4: f64 = 7.85398163397448278999e-01; // 3FE921FB, 54442D18
const PIO4LO: f64 = 3.06161699786838301793e-17; // 3C81A626, 33145C07

/// tan(x + y) (iy = 1) or -1/tan(x + y) (iy = -1), |x| ~<= pi/4.
fn kernel_tan(mut x: f64, mut y: f64, iy: i32) -> f64 {
	let hx = hi(x);
	let ix = hx & 0x7fffffff;
	if ix < 0x3e300000 && x as i32 == 0 {
		// |x| < 2^-28
		if ((ix as u32 | lo(x)) | (iy + 1) as u32) == 0 {
			return 1.0 / x.abs();
		} else if iy == 1 {
			return x;
		} else {
			// compute -1 / (x + y) carefully
			let w = x + y;
			let z = low_cleared(w);
			let v = y - (z - x);
			let a = -1.0 / w;
			let t = low_cleared(a);
			let s = fma(t, z, 1.0);
			return fma(a, fma(t, v, s), t);
		}
	}
	let big = ix >= 0x3FE59428;
	if big {
		// |x| >= 0.6744
		if hx < 0 {
			x = -x;
			y = -y;
		}
		let z = PIO4 - x;
		let w = PIO4LO - y;
		x = z + w;
		y = 0.0;
	}
	let z = x * x;
	let w = z * z;
	// tan(x+y) = x + (T1 x^3 + (x^2 (T1 x^3 + y) + y)); the odd terms in r, the even ones in v
	let r = fma(w, fma(w, fma(w, fma(w, fma(w, T[11], T[9]), T[7]), T[5]), T[3]), T[1]);
	let v = z * fma(w, fma(w, fma(w, fma(w, fma(w, T[12], T[10]), T[8]), T[6]), T[4]), T[2]);
	let s = z * x;
	let r = fma(z, fma(s, r + v, y), y);
	let r = fma(T[0], s, r);
	let w = x + r;
	if big {
		let v = iy as f64;
		let sign = (1 - ((hx >> 30) & 2)) as f64;
		return sign * fma(-2.0, x - (w * w / (w + v) - r), v);
	}
	if iy == 1 {
		w
	} else {
		// compute -1.0 / (x + r) accurately
		let z = low_cleared(w);
		let v = r - (z - x); // z + v = r + x
		let a = -1.0 / w;
		let t = low_cleared(a);
		let s = fma(t, z, 1.0);
		fma(a, fma(t, v, s), t)
	}
}

// ---- the functions ----

/// `Math.sin`.
pub fn sin(x: f64) -> f64 {
	let ix = hi(x) & 0x7fffffff;
	if ix <= 0x3fe921fb {
		return kernel_sin(x, 0.0, 0);
	}
	if ix >= 0x7ff00000 {
		return x - x; // NaN
	}
	let mut y = [0.0; 2];
	let n = rem_pio2(x, &mut y);
	match n & 3 {
		0 => kernel_sin(y[0], y[1], 1),
		1 => kernel_cos(y[0], y[1]),
		2 => -kernel_sin(y[0], y[1], 1),
		_ => -kernel_cos(y[0], y[1]),
	}
}

/// `Math.cos`.
pub fn cos(x: f64) -> f64 {
	let ix = hi(x) & 0x7fffffff;
	if ix <= 0x3fe921fb {
		return kernel_cos(x, 0.0);
	}
	if ix >= 0x7ff00000 {
		return x - x;
	}
	let mut y = [0.0; 2];
	let n = rem_pio2(x, &mut y);
	match n & 3 {
		0 => kernel_cos(y[0], y[1]),
		1 => -kernel_sin(y[0], y[1], 1),
		2 => -kernel_cos(y[0], y[1]),
		_ => kernel_sin(y[0], y[1], 1),
	}
}

/// `Math.tan`.
pub fn tan(x: f64) -> f64 {
	let ix = hi(x) & 0x7fffffff;
	if ix <= 0x3fe921fb {
		return kernel_tan(x, 0.0, 1);
	}
	if ix >= 0x7ff00000 {
		return x - x;
	}
	let mut y = [0.0; 2];
	let n = rem_pio2(x, &mut y);
	// 1 for n even, -1 for n odd
	kernel_tan(y[0], y[1], 1 - ((n & 1) << 1))
}

const PIO2_HI: f64 = 1.57079632679489655800e+00; // 0x3FF921FB, 0x54442D18
const PIO2_LO: f64 = 6.12323399573676603587e-17; // 0x3C91A626, 0x33145C07
const PIO4_HI: f64 = 7.85398163397448278999e-01; // 0x3FE921FB, 0x54442D18
const PI: f64 = 3.14159265358979311600e+00; // 0x400921FB, 0x54442D18
const PS0: f64 = 1.66666666666666657415e-01; // 0x3FC55555, 0x55555555
const PS1: f64 = -3.25565818622400915405e-01; // 0xBFD4D612, 0x03EB6F7D
const PS2: f64 = 2.01212532134862925881e-01; // 0x3FC9C155, 0x0E884455
const PS3: f64 = -4.00555345006794114027e-02; // 0xBFA48228, 0xB5688F3B
const PS4: f64 = 7.91534994289814532176e-04; // 0x3F49EFE0, 0x7501B288
const PS5: f64 = 3.47933107596021167570e-05; // 0x3F023DE1, 0x0DFDF709
const QS1: f64 = -2.40339491173441421878e+00; // 0xC0033A27, 0x1C8A2D4B
const QS2: f64 = 2.02094576023350569471e+00; // 0x40002AE5, 0x9C598AC8
const QS3: f64 = -6.88283971605453293030e-01; // 0xBFE6066C, 0x1B8D0159
const QS4: f64 = 7.70381505559019352791e-02; // 0x3FB3B8C5, 0xB12E9282

fn asin_p(z: f64) -> f64 {
	z * fma(z, fma(z, fma(z, fma(z, fma(z, PS5, PS4), PS3), PS2), PS1), PS0)
}
fn asin_q(z: f64) -> f64 {
	fma(z, fma(z, fma(z, fma(z, QS4, QS3), QS2), QS1), 1.0)
}

/// `Math.asin`.
pub fn asin(x: f64) -> f64 {
	let hx = hi(x);
	let ix = hx & 0x7fffffff;
	if ix >= 0x3ff00000 {
		// |x| >= 1
		if ((ix - 0x3ff00000) as u32 | lo(x)) == 0 {
			// asin(1) = +-pi/2 with inexact
			return fma(x, PIO2_HI, x * PIO2_LO);
		}
		return f64::NAN; // asin(|x| > 1) is NaN
	} else if ix < 0x3fe00000 {
		// |x| < 0.5
		if ix < 0x3e400000 {
			// if |x| < 2^-27
			return x;
		}
		let t = x * x;
		let w = asin_p(t) / asin_q(t);
		return fma(x, w, x);
	}
	// 1 > |x| >= 0.5
	let w = 1.0 - x.abs();
	let t = w * 0.5;
	let p = asin_p(t);
	let q = asin_q(t);
	let s = t.sqrt();
	let t = if ix >= 0x3FEF3333 {
		// if |x| > 0.975
		let w = p / q;
		PIO2_HI - fma(fma(s, w, s), 2.0, -PIO2_LO)
	} else {
		let w = low_cleared(s);
		let c = fma(-w, w, t) / (s + w);
		let r = p / q;
		let p = fma(2.0 * s, r, -fma(-2.0, c, PIO2_LO));
		let q = fma(-2.0, w, PIO4_HI);
		PIO4_HI - (p - q)
	};
	if hx > 0 {
		t
	} else {
		-t
	}
}

/// `Math.acos`.
pub fn acos(x: f64) -> f64 {
	let hx = hi(x);
	let ix = hx & 0x7fffffff;
	if ix >= 0x3ff00000 {
		// |x| >= 1
		if ((ix - 0x3ff00000) as u32 | lo(x)) == 0 {
			// |x| == 1
			return if hx > 0 { 0.0 } else { fma(2.0, PIO2_LO, PI) };
		}
		return f64::NAN; // acos(|x| > 1) is NaN
	}
	if ix < 0x3fe00000 {
		// |x| < 0.5
		if ix <= 0x3c600000 {
			return PIO2_HI + PIO2_LO; // if |x| < 2^-57
		}
		let z = x * x;
		let r = asin_p(z) / asin_q(z);
		PIO2_HI - (x - fma(-x, r, PIO2_LO))
	} else if hx < 0 {
		// x < -0.5
		let z = (1.0 + x) * 0.5;
		let p = asin_p(z);
		let q = asin_q(z);
		let s = z.sqrt();
		let r = p / q;
		let w = fma(r, s, -PIO2_LO);
		fma(-2.0, s + w, PI)
	} else {
		// x > 0.5
		let z = (1.0 - x) * 0.5;
		let s = z.sqrt();
		let df = low_cleared(s);
		let c = fma(-df, df, z) / (s + df);
		let p = asin_p(z);
		let q = asin_q(z);
		let r = p / q;
		let w = fma(r, s, c);
		2.0 * (df + w)
	}
}

const ATANHI: [f64; 4] = [
	4.63647609000806093515e-01, // atan(0.5)hi 0x3FDDAC67, 0x0561BB4F
	7.85398163397448278999e-01, // atan(1.0)hi 0x3FE921FB, 0x54442D18
	9.82793723247329054082e-01, // atan(1.5)hi 0x3FEF730B, 0xD281F69B
	1.57079632679489655800e+00, // atan(inf)hi 0x3FF921FB, 0x54442D18
];
const ATANLO: [f64; 4] = [
	2.26987774529616870924e-17, // atan(0.5)lo 0x3C7A2B7F, 0x222F65E2
	3.06161699786838301793e-17, // atan(1.0)lo 0x3C81A626, 0x33145C07
	1.39033110312309984516e-17, // atan(1.5)lo 0x3C700788, 0x7AF0CBBD
	6.12323399573676603587e-17, // atan(inf)lo 0x3C91A626, 0x33145C07
];
const AT: [f64; 11] = [
	3.33333333333329318027e-01,  // 0x3FD55555, 0x5555550D
	-1.99999999998764832476e-01, // 0xBFC99999, 0x9998EBC4
	1.42857142725034663711e-01,  // 0x3FC24924, 0x920083FF
	-1.11111104054623557880e-01, // 0xBFBC71C6, 0xFE231671
	9.09088713343650656196e-02,  // 0x3FB745CD, 0xC54C206E
	-7.69187620504482999495e-02, // 0xBFB3B0F2, 0xAF749A6D
	6.66107313738753120669e-02,  // 0x3FB10D66, 0xA0D03D51
	-5.83357013379057348645e-02, // 0xBFADDE2D, 0x52DEFD9A
	4.97687799461593236017e-02,  // 0x3FA97B4B, 0x24760DEB
	-3.65315727442169155270e-02, // 0xBFA2B444, 0x2C6A6C2F
	1.62858201153657823623e-02,  // 0x3F90AD3A, 0xE322DA11
];

/// `Math.atan`.
pub fn atan(x: f64) -> f64 {
	let hx = hi(x);
	let ix = hx & 0x7fffffff;
	let id: i32;
	let mut x = x;
	if ix >= 0x44100000 {
		// if |x| >= 2^66
		if ix > 0x7ff00000 || (ix == 0x7ff00000 && lo(x) != 0) {
			return x + x; // NaN
		}
		return if hx > 0 { ATANHI[3] + ATANLO[3] } else { -ATANHI[3] - ATANLO[3] };
	}
	if ix < 0x3fdc0000 {
		// |x| < 0.4375
		if ix < 0x3e400000 {
			// |x| < 2^-27
			return x;
		}
		id = -1;
	} else {
		x = x.abs();
		if ix < 0x3ff30000 {
			// |x| < 1.1875
			if ix < 0x3fe60000 {
				// 7/16 <= |x| < 11/16
				id = 0;
				x = fma(2.0, x, -1.0) / (2.0 + x);
			} else {
				// 11/16 <= |x| < 19/16
				id = 1;
				x = (x - 1.0) / (x + 1.0);
			}
		} else if ix < 0x40038000 {
			// |x| < 2.4375
			id = 2;
			x = (x - 1.5) / fma(1.5, x, 1.0);
		} else {
			// 2.4375 <= |x| < 2^66
			id = 3;
			x = -1.0 / x;
		}
	}
	// end of argument reduction
	let z = x * x;
	let w = z * z;
	// break sum from i=0 to 10 aT[i]z^(i+1) into odd and even poly
	let s1 = z * fma(w, fma(w, fma(w, fma(w, fma(w, AT[10], AT[8]), AT[6]), AT[4]), AT[2]), AT[0]);
	let s2 = w * fma(w, fma(w, fma(w, fma(w, AT[9], AT[7]), AT[5]), AT[3]), AT[1]);
	if id < 0 {
		return fma(-x, s1 + s2, x);
	}
	let id = id as usize;
	let z = ATANHI[id] - (fma(x, s1 + s2, -ATANLO[id]) - x);
	if hx < 0 {
		-z
	} else {
		z
	}
}

const PI_O_4: f64 = 7.8539816339744827900e-01; // 0x3FE921FB, 0x54442D18
const PI_O_2: f64 = 1.5707963267948965580e+00; // 0x3FF921FB, 0x54442D18
const PI_LO: f64 = 1.2246467991473531772e-16; // 0x3CA1A626, 0x33145C07
const TINY: f64 = 1.0e-300;

/// `Math.atan2(y, x)`.
pub fn atan2(y: f64, x: f64) -> f64 {
	let hx = hi(x);
	let ix = hx & 0x7fffffff;
	let lx = lo(x);
	let hy = hi(y);
	let iy = hy & 0x7fffffff;
	let ly = lo(y);
	if (ix as u32 | ((lx | lx.wrapping_neg()) >> 31)) > 0x7ff00000
		|| (iy as u32 | ((ly | ly.wrapping_neg()) >> 31)) > 0x7ff00000
	{
		return x + y; // x or y is NaN
	}
	if ((hx.wrapping_sub(0x3ff00000)) as u32 | lx) == 0 {
		return atan(y); // x = 1.0
	}
	let mut m = ((hy >> 31) & 1) | ((hx >> 30) & 2); // 2 * sign(x) + sign(y)

	// when y = 0
	if (iy as u32 | ly) == 0 {
		match m {
			0 | 1 => return y, // atan(+-0, +anything) = +-0
			2 => return PI + TINY, // atan(+0, -anything) = pi
			_ => return -PI - TINY, // atan(-0, -anything) = -pi
		}
	}
	// when x = 0
	if (ix as u32 | lx) == 0 {
		return if hy < 0 { -PI_O_2 - TINY } else { PI_O_2 + TINY };
	}
	// when x is INF
	if ix == 0x7ff00000 {
		if iy == 0x7ff00000 {
			match m {
				0 => return PI_O_4 + TINY,        // atan(+INF, +INF)
				1 => return -PI_O_4 - TINY,       // atan(-INF, +INF)
				2 => return 3.0 * PI_O_4 + TINY,  // atan(+INF, -INF)
				_ => return -3.0 * PI_O_4 - TINY, // atan(-INF, -INF)
			}
		} else {
			match m {
				0 => return 0.0,       // atan(+..., +INF)
				1 => return -0.0,      // atan(-..., +INF)
				2 => return PI + TINY, // atan(+..., -INF)
				_ => return -PI - TINY, // atan(-..., -INF)
			}
		}
	}
	// when y is INF
	if iy == 0x7ff00000 {
		return if hy < 0 { -PI_O_2 - TINY } else { PI_O_2 + TINY };
	}
	// compute y/x
	let k = (iy - ix) >> 20;
	let z = if k > 60 {
		// |y/x| > 2^60
		m &= 1;
		fma(0.5, PI_LO, PI_O_2)
	} else if hx < 0 && k < -60 {
		0.0 // 0 > |y|/x > -2^-60
	} else {
		atan((y / x).abs()) // safe to do y/x
	};
	match m {
		0 => z,                   // atan(+, +)
		1 => -z,                  // atan(-, +)
		2 => PI - (z - PI_LO),    // atan(+, -)
		_ => (z - PI_LO) - PI, // atan(-, -)
	}
}

const HALF: [f64; 2] = [0.5, -0.5];
const LN2HI: [f64; 2] = [6.93147180369123816490e-01, -6.93147180369123816490e-01]; // 0x3fe62e42, 0xfee00000
const LN2LO: [f64; 2] = [1.90821492927058770002e-10, -1.90821492927058770002e-10]; // 0x3dea39ef, 0x35793c76
const INVLN2: f64 = 1.44269504088896338700e+00; // 0x3ff71547, 0x652b82fe
const P1: f64 = 1.66666666666666019037e-01; // 0x3FC55555, 0x5555553E
const P2: f64 = -2.77777777770155933842e-03; // 0xBF66C16C, 0x16BEBD93
const P3: f64 = 6.61375632143793436117e-05; // 0x3F11566A, 0xAF25DE2C
const P4: f64 = -1.65339022054652515390e-06; // 0xBEBBBD41, 0xC5D26BF1
const P5: f64 = 4.13813679705723846039e-08; // 0x3E663769, 0x72BEA4D0
const E: f64 = 2.718281828459045; // 0x4005bf0a, 0x8b145769
const O_THRESHOLD: f64 = 7.09782712893383973096e+02; // 0x40862E42, 0xFEFA39EF
const U_THRESHOLD: f64 = -7.45133219101941108420e+02; // 0xc0874910, 0xD52D3051
const TWOM1000: f64 = 9.33263618503218878990e-302; // 2^-1000
const TWO1023: f64 = 8.988465674311579539e307; // 2^1023
const HUGE: f64 = 1.0e+300;

/// `Math.exp`.
pub fn exp(x: f64) -> f64 {
	let mut hx = hi(x) as u32;
	let xsb = (hx >> 31) as usize; // sign bit of x
	hx &= 0x7fffffff; // high word of |x|
	let mut x = x;
	let mut hi_part = 0.0;
	let mut lo_part = 0.0;
	let mut k: i32 = 0;

	// filter out non-finite argument
	if hx >= 0x40862E42 {
		// if |x| >= 709.78...
		if hx >= 0x7ff00000 {
			if ((hx & 0xfffff) | lo(x)) != 0 {
				return x + x; // NaN
			}
			return if xsb == 0 { x } else { 0.0 }; // exp(+-inf) = {inf, 0}
		}
		if x > O_THRESHOLD {
			return HUGE * HUGE; // overflow
		}
		if x < U_THRESHOLD {
			return TWOM1000 * TWOM1000; // underflow
		}
	}

	// argument reduction
	if hx > 0x3fd62e42 {
		// if |x| > 0.5 ln2
		if hx < 0x3FF0A2B2 {
			// and |x| < 1.5 ln2
			if x == 1.0 {
				return E;
			}
			hi_part = x - LN2HI[xsb];
			lo_part = LN2LO[xsb];
			k = 1 - xsb as i32 - xsb as i32;
		} else {
			k = fma(INVLN2, x, HALF[xsb]) as i32;
			let t = k as f64;
			hi_part = fma(-t, LN2HI[0], x); // t * ln2HI is exact here
			lo_part = t * LN2LO[0];
		}
		x = hi_part - lo_part;
	} else if hx < 0x3e300000 {
		// when |x| < 2^-28
		if HUGE + x > 1.0 {
			return 1.0 + x; // trigger inexact
		}
	} else {
		k = 0;
	}

	// x is now in primary range
	let t = x * x;
	let twopk = if k >= -1021 {
		from_words((0x3ff00000 + (k << 20)) as u32, 0)
	} else {
		from_words((0x3ff00000 + ((k + 1000) << 20)) as u32, 0)
	};
	let c = fma(-t, fma(t, fma(t, fma(t, fma(t, P5, P4), P3), P2), P1), x);
	if k == 0 {
		return 1.0 - ((x * c) / (c - 2.0) - x);
	}
	let y = 1.0 - ((lo_part - (x * c) / (2.0 - c)) - hi_part);
	if k >= -1021 {
		if k == 1024 {
			return y * 2.0 * TWO1023;
		}
		y * twopk
	} else {
		y * twopk * TWOM1000
	}
}

const LN2_HI: f64 = 6.93147180369123816490e-01; // 3fe62e42 fee00000
const LN2_LO: f64 = 1.90821492927058770002e-10; // 3dea39ef 35793c76
const TWO54: f64 = 1.80143985094819840000e+16; // 43500000 00000000
const LG1: f64 = 6.666666666666735130e-01; // 3FE55555 55555593
const LG2: f64 = 3.999999999940941908e-01; // 3FD99999 9997FA04
const LG3: f64 = 2.857142874366239149e-01; // 3FD24924 94229359
const LG4: f64 = 2.222219843214978396e-01; // 3FCC71C5 1D8E78AF
const LG5: f64 = 1.818357216161805012e-01; // 3FC74664 96CB03DE
const LG6: f64 = 1.531383769920937332e-01; // 3FC39A09 D078C69F
const LG7: f64 = 1.479819860511658591e-01; // 3FC2F112 DF3E5244

/// `Math.log`.
pub fn log(x: f64) -> f64 {
	let mut hx = hi(x);
	let lx = lo(x);
	let mut k: i32 = 0;
	let mut x = x;
	if hx < 0x00100000 {
		// x < 2^-1022
		if ((hx & 0x7fffffff) as u32 | lx) == 0 {
			return f64::NEG_INFINITY; // log(+-0) = -inf
		}
		if hx < 0 {
			return f64::NAN; // log(-#) = NaN
		}
		k -= 54;
		x *= TWO54; // subnormal number, scale up x
		hx = hi(x);
	}
	if hx >= 0x7ff00000 {
		return x + x;
	}
	k += (hx >> 20) - 1023;
	hx &= 0x000fffff;
	let i = (hx + 0x95f64) & 0x100000;
	x = with_hi(x, (hx | (i ^ 0x3ff00000)) as u32); // normalize x or x/2
	k += i >> 20;
	let f = x - 1.0;
	if (0x000fffff & (2 + hx)) < 3 {
		// -2^-20 <= f < 2^-20
		if f == 0.0 {
			if k == 0 {
				return 0.0;
			}
			let dk = k as f64;
			return fma(dk, LN2_HI, dk * LN2_LO);
		}
		let r = (f * f) * fma(-0.33333333333333333, f, 0.5);
		if k == 0 {
			return f - r;
		}
		let dk = k as f64;
		return fma(dk, LN2_HI, -(fma(-dk, LN2_LO, r) - f));
	}
	let s = f / (2.0 + f);
	let dk = k as f64;
	let z = s * s;
	let mut i = hx - 0x6147a;
	let w = z * z;
	let j = 0x6b851 - hx;
	let t1 = w * fma(w, fma(w, LG6, LG4), LG2);
	let t2 = z * fma(w, fma(w, fma(w, LG7, LG5), LG3), LG1);
	i |= j;
	let r = t2 + t1;
	if i > 0 {
		let hfsq = (0.5 * f) * f;
		if k == 0 {
			f - fma(-s, hfsq + r, hfsq)
		} else {
			fma(dk, LN2_HI, -((hfsq - fma(s, hfsq + r, dk * LN2_LO)) - f))
		}
	} else if k == 0 {
		fma(-s, f - r, f)
	} else {
		fma(dk, LN2_HI, -(fma(s, f - r, -(dk * LN2_LO)) - f))
	}
}
