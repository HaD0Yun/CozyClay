//! PNG writing for the oracle's frames (8-bit RGBA, rows top down, deflate "stored" blocks: no compression code, no
//! outside crate). `tools/oracle/picture/png.mjs` reads them. Map file.

fn crc32(data: &[u8]) -> u32 {
	let mut c = 0xffff_ffffu32;
	for &b in data {
		c ^= b as u32;
		for _ in 0..8 {
			c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
		}
	}
	!c
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
	out.extend_from_slice(&(data.len() as u32).to_be_bytes());
	let start = out.len();
	out.extend_from_slice(kind);
	out.extend_from_slice(data);
	let crc = crc32(&out[start..]);
	out.extend_from_slice(&crc.to_be_bytes());
}

pub fn encode_rgba(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
	assert_eq!(rgba.len(), (width * height * 4) as usize, "RGBA of {width} x {height}");
	let stride = width as usize * 4;
	let mut raw = Vec::with_capacity((stride + 1) * height as usize);
	for y in 0..height as usize {
		raw.push(0);
		raw.extend_from_slice(&rgba[y * stride..(y + 1) * stride]);
	}
	// zlib: header, stored blocks of at most 65,535 bytes, Adler-32
	let mut z = vec![0x78, 0x01];
	let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
	for (i, b) in blocks.iter().enumerate() {
		z.push(if i + 1 == blocks.len() { 1 } else { 0 });
		z.extend_from_slice(&(b.len() as u16).to_le_bytes());
		z.extend_from_slice(&(!(b.len() as u16)).to_le_bytes());
		z.extend_from_slice(b);
	}
	let (mut s1, mut s2) = (1u32, 0u32);
	for &b in &raw {
		s1 = (s1 + b as u32) % 65_521;
		s2 = (s2 + s1) % 65_521;
	}
	z.extend_from_slice(&((s2 << 16) | s1).to_be_bytes());
	let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
	let mut ihdr = Vec::with_capacity(13);
	ihdr.extend_from_slice(&width.to_be_bytes());
	ihdr.extend_from_slice(&height.to_be_bytes());
	ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
	chunk(&mut out, b"IHDR", &ihdr);
	chunk(&mut out, b"IDAT", &z);
	chunk(&mut out, b"IEND", &[]);
	out
}
