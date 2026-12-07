//! A PNG writer with no dependency: 8-bit RGBA, filter 0 on every row, the pixel data in stored (uncompressed)
//! deflate blocks. Valid for every reader and byte-identical everywhere; the measure lane may add compression
//! behind the same function as long as the bytes stay the same natively and in WASM.

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
/// The longest stored deflate block.
const BLOCK: usize = 65535;

fn crc32(bytes: &[u8]) -> u32 {
	let mut crc = 0xffff_ffffu32;
	for &byte in bytes {
		crc ^= byte as u32;
		for _ in 0..8 {
			crc = if crc & 1 == 1 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
		}
	}
	!crc
}

fn adler32(bytes: &[u8]) -> u32 {
	let (mut a, mut b) = (1u32, 0u32);
	for &byte in bytes {
		a = (a + byte as u32) % 65521;
		b = (b + a) % 65521;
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

/// `rgba` holds `width * height * 4` bytes, rows top to bottom. A shorter buffer is padded with zero bytes and a
/// longer one cut, so the file is always a valid picture of the stated size.
pub fn encode(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
	let row = width as usize * 4;
	let mut raw = Vec::with_capacity((row + 1) * height as usize);
	for y in 0..height as usize {
		raw.push(0); // filter: none
		for i in 0..row {
			raw.push(rgba.get(y * row + i).copied().unwrap_or(0));
		}
	}
	let mut zlib = vec![0x78, 0x01];
	let mut blocks = raw.chunks(BLOCK).peekable();
	if blocks.peek().is_none() {
		zlib.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
	}
	while let Some(block) = blocks.next() {
		zlib.push(if blocks.peek().is_none() { 1 } else { 0 });
		zlib.extend_from_slice(&(block.len() as u16).to_le_bytes());
		zlib.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
		zlib.extend_from_slice(block);
	}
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

	#[test]
	fn checksums_match_the_standard_test_vectors() {
		assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
		assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
	}

	#[test]
	fn a_two_pixel_image_is_the_expected_file() {
		let bytes = encode(2, 1, &[255, 0, 0, 255, 0, 0, 255, 255]);
		assert_eq!(&bytes[..8], &SIGNATURE);
		assert_eq!(&bytes[12..16], b"IHDR");
		assert_eq!(&bytes[16..24], &[0, 0, 0, 2, 0, 0, 0, 1]);
		// IDAT data: zlib header, one final stored block of 9 bytes (filter byte + 8), adler32
		let idat = &bytes[8 + 25 + 8..];
		assert_eq!(&idat[..7], &[0x78, 0x01, 1, 9, 0, 0xf6, 0xff]);
		assert_eq!(&idat[7..16], &[0, 255, 0, 0, 255, 0, 0, 255, 255]);
		assert_eq!(&bytes[bytes.len() - 12..bytes.len() - 4], &[0, 0, 0, 0, b'I', b'E', b'N', b'D']);
		assert_eq!(bytes.len(), 8 + 25 + (12 + 2 + 5 + 9 + 4) + 12);
	}

	#[test]
	fn a_large_image_is_split_into_blocks() {
		let (width, height) = (200u32, 100u32);
		let bytes = encode(width, height, &vec![7u8; (width * height * 4) as usize]);
		let raw = (width as usize * 4 + 1) * height as usize;
		let blocks = raw.div_ceil(BLOCK);
		assert_eq!(bytes.len(), 8 + 25 + (12 + 2 + blocks * 5 + raw + 4) + 12);
	}
}
