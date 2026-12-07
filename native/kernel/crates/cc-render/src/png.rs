//! A PNG writer with no dependency: 8-bit RGBA, the Sub filter on every row, the pixel data deflated in one block
//! with the fixed Huffman codes and a greedy LZ77 search (a hash of three bytes, a bounded chain). Integer
//! arithmetic only, so the same image gives the same bytes natively and in WASM. A flat-coloured frame shrinks to a
//! few percent of its raw size.

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
/// The LZ77 window (deflate's largest) and the longest match.
const WINDOW: usize = 32768;
const MAX_MATCH: usize = 258;
const MIN_MATCH: usize = 3;
/// How many earlier places with the same three bytes are tried per position.
const CHAIN: usize = 24;
const HASH_BITS: u32 = 15;

fn crc32(bytes: &[u8]) -> u32 {
	let mut table = [0u32; 256];
	for (n, slot) in table.iter_mut().enumerate() {
		let mut c = n as u32;
		for _ in 0..8 {
			c = if c & 1 == 1 { (c >> 1) ^ 0xedb8_8320 } else { c >> 1 };
		}
		*slot = c;
	}
	let mut crc = 0xffff_ffffu32;
	for &byte in bytes {
		crc = table[((crc ^ byte as u32) & 0xff) as usize] ^ (crc >> 8);
	}
	!crc
}

fn adler32(bytes: &[u8]) -> u32 {
	let (mut a, mut b) = (1u32, 0u32);
	for chunk in bytes.chunks(5552) {
		for &byte in chunk {
			a += byte as u32;
			b += a;
		}
		a %= 65521;
		b %= 65521;
	}
	(b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
	out.extend_from_slice(&(data.len() as u32).to_be_bytes());
	let start = out.len();
	out.extend_from_slice(kind);
	out.extend_from_slice(data);
	let crc = crc32(&out[start..]);
	out.extend_from_slice(&crc.to_be_bytes());
}

/// Bits packed from the least significant end of each byte, as deflate packs them.
struct Bits {
	out: Vec<u8>,
	acc: u64,
	n: u32,
}

impl Bits {
	fn put(&mut self, value: u32, count: u32) {
		self.acc |= (value as u64) << self.n;
		self.n += count;
		while self.n >= 8 {
			self.out.push(self.acc as u8);
			self.acc >>= 8;
			self.n -= 8;
		}
	}
	/// A Huffman code, written from its most significant bit.
	fn code(&mut self, code: u32, len: u32) {
		let mut reversed = 0;
		for i in 0..len {
			reversed |= ((code >> i) & 1) << (len - 1 - i);
		}
		self.put(reversed, len);
	}
	fn finish(mut self) -> Vec<u8> {
		if self.n > 0 {
			self.out.push(self.acc as u8);
		}
		self.out
	}
}

/// The fixed literal/length code of a symbol 0..287.
fn fixed(bits: &mut Bits, symbol: u32) {
	match symbol {
		0..=143 => bits.code(0x30 + symbol, 8),
		144..=255 => bits.code(0x190 + symbol - 144, 9),
		256..=279 => bits.code(symbol - 256, 7),
		_ => bits.code(0xc0 + symbol - 280, 8),
	}
}

const LENGTH_BASE: [u32; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LENGTH_EXTRA: [u32; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DIST_BASE: [u32; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const DIST_EXTRA: [u32; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

fn put_match(bits: &mut Bits, length: usize, distance: usize) {
	let l = length as u32;
	let li = LENGTH_BASE.iter().rposition(|b| *b <= l).unwrap();
	fixed(bits, 257 + li as u32);
	bits.put(l - LENGTH_BASE[li], LENGTH_EXTRA[li]);
	let d = distance as u32;
	let di = DIST_BASE.iter().rposition(|b| *b <= d).unwrap();
	bits.code(di as u32, 5);
	bits.put(d - DIST_BASE[di], DIST_EXTRA[di]);
}

fn hash(data: &[u8], i: usize) -> usize {
	let v = (data[i] as u32) | (data[i + 1] as u32) << 8 | (data[i + 2] as u32) << 16;
	(v.wrapping_mul(2_654_435_761) >> (32 - HASH_BITS)) as usize
}

/// Raw deflate of `data` in one final block with the fixed codes.
pub fn deflate(data: &[u8]) -> Vec<u8> {
	let mut bits = Bits { out: Vec::with_capacity(data.len() / 8 + 16), acc: 0, n: 0 };
	bits.put(1, 1);
	bits.put(1, 2);
	let mut head = vec![usize::MAX; 1 << HASH_BITS];
	let mut prev = vec![usize::MAX; WINDOW];
	let insert = |head: &mut Vec<usize>, prev: &mut Vec<usize>, i: usize| {
		if i + MIN_MATCH <= data.len() {
			let h = hash(data, i);
			prev[i % WINDOW] = head[h];
			head[h] = i;
		}
	};
	let mut i = 0;
	while i < data.len() {
		let mut best = (0usize, 0usize);
		if i + MIN_MATCH <= data.len() {
			let h = hash(data, i);
			let mut at = head[h];
			let mut tries = 0;
			let limit = (data.len() - i).min(MAX_MATCH);
			while at != usize::MAX && i - at <= WINDOW && tries < CHAIN {
				let mut n = 0;
				while n < limit && data[at + n] == data[i + n] {
					n += 1;
				}
				if n > best.0 {
					best = (n, i - at);
					if n == limit {
						break;
					}
				}
				let next = prev[at % WINDOW];
				if next == usize::MAX || next >= at {
					break;
				}
				at = next;
				tries += 1;
			}
		}
		if best.0 >= MIN_MATCH {
			put_match(&mut bits, best.0, best.1);
			for k in 0..best.0 {
				insert(&mut head, &mut prev, i + k);
			}
			i += best.0;
		} else {
			fixed(&mut bits, data[i] as u32);
			insert(&mut head, &mut prev, i);
			i += 1;
		}
	}
	fixed(&mut bits, 256);
	bits.finish()
}

/// `rgba` holds `width * height * 4` bytes, rows top to bottom. A shorter buffer is padded with zero bytes and a
/// longer one cut, so the file is always a valid picture of the stated size.
pub fn encode(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
	let row = width as usize * 4;
	let mut raw = Vec::with_capacity((row + 1) * height as usize);
	for y in 0..height as usize {
		raw.push(1); // filter: Sub, each byte minus the one a pixel to its left
		for i in 0..row {
			let at = |k: usize| rgba.get(y * row + k).copied().unwrap_or(0);
			let left = if i >= 4 { at(i - 4) } else { 0 };
			raw.push(at(i).wrapping_sub(left));
		}
	}
	let mut zlib = vec![0x78, 0x01];
	zlib.extend_from_slice(&deflate(&raw));
	zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

	let mut out = SIGNATURE.to_vec();
	let mut header = Vec::with_capacity(13);
	header.extend_from_slice(&width.to_be_bytes());
	header.extend_from_slice(&height.to_be_bytes());
	header.extend_from_slice(&[8, 6, 0, 0, 0]); // 8 bits, RGBA, deflate, adaptive filtering, no interlace
	chunk(&mut out, b"IHDR", &header);
	chunk(&mut out, b"IDAT", &zlib);
	chunk(&mut out, b"IEND", &[]);
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	/// A small inflater for fixed-code blocks, to read back what `deflate` wrote.
	fn inflate_fixed(data: &[u8]) -> Vec<u8> {
		let mut pos = 0usize;
		let bit = |pos: &mut usize| -> u32 {
			let b = (data[*pos / 8] >> (*pos % 8)) & 1;
			*pos += 1;
			b as u32
		};
		let bits = |pos: &mut usize, n: u32| -> u32 { (0..n).fold(0, |acc, i| acc | bit(pos) << i) };
		assert_eq!(bits(&mut pos, 3), 0b011);
		let mut out: Vec<u8> = Vec::new();
		loop {
			// read a fixed literal/length symbol, most significant bit first
			let mut code = 0u32;
			let mut len = 0;
			let symbol = loop {
				code = (code << 1) | bit(&mut pos);
				len += 1;
				match len {
					7 if code <= 0x17 => break code + 256,
					8 if (0x30..=0xbf).contains(&code) => break code - 0x30,
					8 if (0xc0..=0xc7).contains(&code) => break code - 0xc0 + 280,
					9 if code >= 0x190 => break code - 0x190 + 144,
					_ => {}
				}
			};
			if symbol < 256 {
				out.push(symbol as u8);
			} else if symbol == 256 {
				return out;
			} else {
				let li = (symbol - 257) as usize;
				let length = LENGTH_BASE[li] + bits(&mut pos, LENGTH_EXTRA[li]);
				let mut dcode = 0;
				for _ in 0..5 {
					dcode = (dcode << 1) | bit(&mut pos);
				}
				let distance = DIST_BASE[dcode as usize] + bits(&mut pos, DIST_EXTRA[dcode as usize]);
				for _ in 0..length {
					let b = out[out.len() - distance as usize];
					out.push(b);
				}
			}
		}
	}

	#[test]
	fn checksums_match_the_standard_test_vectors() {
		assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
		assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
	}

	#[test]
	fn deflate_reads_back() {
		let mut data = Vec::new();
		for i in 0..70000u32 {
			data.push(if i % 1000 < 600 { 7 } else { (i * 31 % 251) as u8 });
		}
		assert_eq!(inflate_fixed(&deflate(&data)), data);
		assert_eq!(inflate_fixed(&deflate(&[])), Vec::<u8>::new());
		assert_eq!(inflate_fixed(&deflate(&[1, 2])), vec![1, 2]);
	}

	#[test]
	fn a_flat_image_is_small_and_reads_back() {
		let (width, height) = (200u32, 100u32);
		let rgba = vec![7u8; (width * height * 4) as usize];
		let bytes = encode(width, height, &rgba);
		assert_eq!(&bytes[..8], &SIGNATURE);
		assert!(bytes.len() < 2000, "{}", bytes.len());
		let idat = &bytes[8 + 25 + 8..bytes.len() - 12 - 4];
		let raw = inflate_fixed(&idat[2..idat.len() - 4]);
		assert_eq!(raw.len(), (width as usize * 4 + 1) * height as usize);
		// row 0: filter 1, the first pixel as is, then zeros
		assert_eq!(&raw[..9], &[1, 7, 7, 7, 7, 0, 0, 0, 0]);
	}
}
