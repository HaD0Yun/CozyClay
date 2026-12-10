//! Port of `src/mp4-muxer.js` (lane tr-assets): ordered encoded H.264 video chunks packaged into a fast-start,
//! video-only MP4 (the `moov` box before `mdat`), as the page's offscreen export hands them over from the browser's
//! WebCodecs encoder (src/offscreen-export.js keeps the encoder: a browser library).
//!
//! The JS handed the chunks to an outside muxer library; this file writes the ISO base media boxes itself. What the
//! file holds is the same (one `avc1` track, the encoder's AVC decoder configuration as `avcC`, every chunk one sample
//! at its own timestamp and duration, key chunks listed as sync samples), but the bytes are this writer's, not the
//! library's (box order inside `moov`, the time scales, the brand list): a behaviour listed in tr-tr-assets.md.

/// One encoded chunk (WebCodecs `EncodedVideoChunk` copied out): its bytes, whether it is a key frame, its timestamp
/// and duration in microseconds.
#[derive(Debug, Clone, PartialEq)]
pub struct Chunk {
	pub data: Vec<u8>,
	pub key: bool,
	pub timestamp_us: f64,
	pub duration_us: f64,
}

/// The movie's time scale (units per second) of `mvhd` and `tkhd`.
const MOVIE_SCALE: u32 = 1000;
/// The track's time scale: microseconds, the unit WebCodecs stamps chunks in.
const TRACK_SCALE: u32 = 1_000_000;

/// JS `codecFamily(codec)`: "avc" for an `avc1.*` codec string, else the JS's RangeError text.
pub fn codec_family(codec: &str) -> Result<&'static str, String> {
	if codec.starts_with("avc1") {
		Ok("avc")
	} else {
		Err(format!("unsupported MP4 video codec: {codec}"))
	}
}

fn u16be(out: &mut Vec<u8>, v: u16) {
	out.extend_from_slice(&v.to_be_bytes());
}
fn u32be(out: &mut Vec<u8>, v: u32) {
	out.extend_from_slice(&v.to_be_bytes());
}
fn u64be(out: &mut Vec<u8>, v: u64) {
	out.extend_from_slice(&v.to_be_bytes());
}

/// A box: size, four-character type, body.
fn boxed(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
	let mut out = Vec::with_capacity(body.len() + 8);
	u32be(&mut out, (body.len() + 8) as u32);
	out.extend_from_slice(kind);
	out.extend_from_slice(body);
	out
}

/// A full box: a box whose body starts with a version byte and 24 bits of flags.
fn full(kind: &[u8; 4], version: u8, flags: u32, body: &[u8]) -> Vec<u8> {
	let mut b = Vec::with_capacity(body.len() + 4);
	u32be(&mut b, ((version as u32) << 24) | (flags & 0x00ff_ffff));
	b.extend_from_slice(body);
	boxed(kind, &b)
}

/// The unity matrix of `mvhd` and `tkhd` (16.16 and 2.30 fixed point).
fn unity(out: &mut Vec<u8>) {
	for v in [0x0001_0000u32, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000] {
		u32be(out, v);
	}
}

fn round_ticks(us: f64, scale: u32) -> u64 {
	let t = (us * scale as f64 / 1_000_000.0).round();
	if t.is_finite() && t > 0.0 {
		t as u64
	} else {
		0
	}
}

/// The JS `muxMP4({ chunks, codec, decoderConfig })`: the MP4 file's bytes. `description` is the encoder's AVC decoder
/// configuration record (`decoderConfig.description`); `width` and `height` the coded size of the frames.
pub fn mux_mp4(chunks: &[Chunk], codec: &str, description: Option<&[u8]>, width: u32, height: u32) -> Result<Vec<u8>, String> {
	if chunks.is_empty() {
		return Err("MP4 needs at least one encoded frame".into());
	}
	let family = codec_family(codec)?;
	let description = match description {
		Some(d) if !d.is_empty() => d,
		_ if family == "avc" => return Err("H.264 MP4 needs the encoder's AVC decoder configuration".into()),
		_ => &[],
	};

	// the samples in decode order, as handed over (the JS added them in that order); the first timestamp is time 0
	let first = chunks[0].timestamp_us;
	let pts: Vec<u64> = chunks.iter().map(|c| round_ticks(c.timestamp_us - first, TRACK_SCALE)).collect();
	let in_order = pts.windows(2).all(|w| w[0] <= w[1]);
	// in presentation order (no B frames) a sample lasts until the next one starts, the last one its own duration;
	// otherwise each its own duration, and the composition offsets go into `ctts`
	let durations: Vec<u32> = (0..chunks.len())
		.map(|i| match (in_order, pts.get(i + 1)) {
			(true, Some(next)) => (next - pts[i]) as u32,
			_ => round_ticks(chunks[i].duration_us, TRACK_SCALE) as u32,
		})
		.collect();
	let track_ticks: u64 = durations.iter().map(|&d| d as u64).sum();
	let movie_ticks = round_ticks(track_ticks as f64, MOVIE_SCALE);
	let mut dts = 0u64;
	let mut offsets = Vec::with_capacity(chunks.len());
	for (p, d) in pts.iter().zip(&durations) {
		offsets.push(*p as i64 - dts as i64);
		dts += *d as u64;
	}
	let reordered = offsets.iter().any(|&o| o != 0);

	let ftyp = {
		let mut b = Vec::new();
		b.extend_from_slice(b"isom");
		u32be(&mut b, 0x200);
		for brand in [b"isom", b"iso2", b"avc1", b"mp41"] {
			b.extend_from_slice(brand);
		}
		boxed(b"ftyp", &b)
	};

	let mvhd = {
		let mut b = Vec::new();
		u32be(&mut b, 0); // creation time
		u32be(&mut b, 0); // modification time
		u32be(&mut b, MOVIE_SCALE);
		u32be(&mut b, movie_ticks as u32);
		u32be(&mut b, 0x0001_0000); // rate 1.0
		u16be(&mut b, 0x0100); // volume 1.0
		b.extend_from_slice(&[0; 10]);
		unity(&mut b);
		b.extend_from_slice(&[0; 24]); // pre-defined
		u32be(&mut b, 2); // next track id
		full(b"mvhd", 0, 0, &b)
	};

	let tkhd = {
		let mut b = Vec::new();
		u32be(&mut b, 0);
		u32be(&mut b, 0);
		u32be(&mut b, 1); // track id
		u32be(&mut b, 0);
		u32be(&mut b, movie_ticks as u32);
		b.extend_from_slice(&[0; 8]);
		u16be(&mut b, 0); // layer
		u16be(&mut b, 0); // alternate group
		u16be(&mut b, 0); // volume: video
		u16be(&mut b, 0);
		unity(&mut b);
		u32be(&mut b, width << 16);
		u32be(&mut b, height << 16);
		full(b"tkhd", 0, 3, &b)
	};

	let mdhd = {
		let mut b = Vec::new();
		u32be(&mut b, 0);
		u32be(&mut b, 0);
		u32be(&mut b, TRACK_SCALE);
		u32be(&mut b, track_ticks as u32);
		u16be(&mut b, 0x55c4); // language "und"
		u16be(&mut b, 0);
		full(b"mdhd", 0, 0, &b)
	};

	let hdlr = {
		let mut b = Vec::new();
		u32be(&mut b, 0);
		b.extend_from_slice(b"vide");
		b.extend_from_slice(&[0; 12]);
		b.extend_from_slice(b"VideoHandler\0");
		full(b"hdlr", 0, 0, &b)
	};

	let vmhd = full(b"vmhd", 0, 1, &[0; 8]);
	let dinf = {
		let url = full(b"url ", 0, 1, &[]);
		let mut d = Vec::new();
		u32be(&mut d, 1);
		d.extend_from_slice(&url);
		boxed(b"dinf", &full(b"dref", 0, 0, &d))
	};

	let stsd = {
		let mut e = Vec::new();
		e.extend_from_slice(&[0; 6]);
		u16be(&mut e, 1); // data reference index
		e.extend_from_slice(&[0; 16]);
		u16be(&mut e, width as u16);
		u16be(&mut e, height as u16);
		u32be(&mut e, 0x0048_0000); // 72 dpi
		u32be(&mut e, 0x0048_0000);
		u32be(&mut e, 0);
		u16be(&mut e, 1); // frame count
		e.extend_from_slice(&[0; 32]); // compressor name
		u16be(&mut e, 0x0018); // depth
		u16be(&mut e, 0xffff); // pre-defined -1
		e.extend_from_slice(&boxed(b"avcC", description));
		let entry = boxed(b"avc1", &e);
		let mut b = Vec::new();
		u32be(&mut b, 1);
		b.extend_from_slice(&entry);
		full(b"stsd", 0, 0, &b)
	};

	// stts: runs of equal durations
	let stts = {
		let mut runs: Vec<(u32, u32)> = Vec::new();
		for &d in &durations {
			match runs.last_mut() {
				Some((n, v)) if *v == d => *n += 1,
				_ => runs.push((1, d)),
			}
		}
		let mut b = Vec::new();
		u32be(&mut b, runs.len() as u32);
		for (n, d) in runs {
			u32be(&mut b, n);
			u32be(&mut b, d);
		}
		full(b"stts", 0, 0, &b)
	};
	let ctts = reordered.then(|| {
		let mut runs: Vec<(u32, i64)> = Vec::new();
		for &o in &offsets {
			match runs.last_mut() {
				Some((n, v)) if *v == o => *n += 1,
				_ => runs.push((1, o)),
			}
		}
		let mut b = Vec::new();
		u32be(&mut b, runs.len() as u32);
		for (n, o) in runs {
			u32be(&mut b, n);
			u32be(&mut b, o as i32 as u32);
		}
		full(b"ctts", 1, 0, &b)
	});
	let stss = {
		let keys: Vec<u32> = chunks.iter().enumerate().filter(|(_, c)| c.key).map(|(i, _)| i as u32 + 1).collect();
		let mut b = Vec::new();
		u32be(&mut b, keys.len() as u32);
		for k in keys {
			u32be(&mut b, k);
		}
		full(b"stss", 0, 0, &b)
	};
	// one chunk of every sample
	let stsc = {
		let mut b = Vec::new();
		u32be(&mut b, 1);
		u32be(&mut b, 1);
		u32be(&mut b, chunks.len() as u32);
		u32be(&mut b, 1);
		full(b"stsc", 0, 0, &b)
	};
	let stsz = {
		let mut b = Vec::new();
		u32be(&mut b, 0);
		u32be(&mut b, chunks.len() as u32);
		for c in chunks {
			u32be(&mut b, c.data.len() as u32);
		}
		full(b"stsz", 0, 0, &b)
	};

	let media_bytes: u64 = chunks.iter().map(|c| c.data.len() as u64).sum();
	let large = media_bytes + 16 > u32::MAX as u64;
	// the moov box's size does not depend on the offset's value, only on its width: built once with 0, then again
	let build_moov = |offset: u64| -> Vec<u8> {
		let chunk_offsets = if large {
			let mut b = Vec::new();
			u32be(&mut b, 1);
			u64be(&mut b, offset);
			full(b"co64", 0, 0, &b)
		} else {
			let mut b = Vec::new();
			u32be(&mut b, 1);
			u32be(&mut b, offset as u32);
			full(b"stco", 0, 0, &b)
		};
		let mut stbl = Vec::new();
		stbl.extend_from_slice(&stsd);
		stbl.extend_from_slice(&stts);
		if let Some(c) = &ctts {
			stbl.extend_from_slice(c);
		}
		stbl.extend_from_slice(&stss);
		stbl.extend_from_slice(&stsc);
		stbl.extend_from_slice(&stsz);
		stbl.extend_from_slice(&chunk_offsets);
		let mut minf = Vec::new();
		minf.extend_from_slice(&vmhd);
		minf.extend_from_slice(&dinf);
		minf.extend_from_slice(&boxed(b"stbl", &stbl));
		let mut mdia = Vec::new();
		mdia.extend_from_slice(&mdhd);
		mdia.extend_from_slice(&hdlr);
		mdia.extend_from_slice(&boxed(b"minf", &minf));
		let mut trak = Vec::new();
		trak.extend_from_slice(&tkhd);
		trak.extend_from_slice(&boxed(b"mdia", &mdia));
		let mut moov = Vec::new();
		moov.extend_from_slice(&mvhd);
		moov.extend_from_slice(&boxed(b"trak", &trak));
		boxed(b"moov", &moov)
	};
	let head = (ftyp.len() + build_moov(0).len()) as u64;
	let mdat_header = if large { 16 } else { 8 };
	let moov = build_moov(head + mdat_header);

	let mut out = Vec::with_capacity((head + mdat_header + media_bytes) as usize);
	out.extend_from_slice(&ftyp);
	out.extend_from_slice(&moov);
	if large {
		u32be(&mut out, 1);
		out.extend_from_slice(b"mdat");
		u64be(&mut out, media_bytes + 16);
	} else {
		u32be(&mut out, (media_bytes + 8) as u32);
		out.extend_from_slice(b"mdat");
	}
	for c in chunks {
		out.extend_from_slice(&c.data);
	}
	Ok(out)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn find(bytes: &[u8], kind: &[u8; 4]) -> Option<usize> {
		bytes.windows(4).position(|w| w == kind)
	}
	fn be32(b: &[u8], at: usize) -> u32 {
		u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
	}

	fn chunk(n: usize, key: bool, i: usize) -> Chunk {
		Chunk { data: vec![i as u8; n], key, timestamp_us: (i as f64 * 1_000_000.0 / 24.0).round(), duration_us: (1_000_000.0f64 / 24.0).round() }
	}

	#[test]
	fn refuses_what_the_js_refuses() {
		assert_eq!(mux_mp4(&[], "avc1.640032", Some(&[1]), 4, 4).unwrap_err(), "MP4 needs at least one encoded frame");
		assert_eq!(mux_mp4(&[chunk(3, true, 0)], "vp09.00", Some(&[1]), 4, 4).unwrap_err(), "unsupported MP4 video codec: vp09.00");
		assert_eq!(mux_mp4(&[chunk(3, true, 0)], "avc1.640032", None, 4, 4).unwrap_err(), "H.264 MP4 needs the encoder's AVC decoder configuration");
	}

	#[test]
	fn fast_start_layout_and_tables() {
		let chunks: Vec<Chunk> = (0..5).map(|i| chunk(10 + i, i % 3 == 0, i)).collect();
		let out = mux_mp4(&chunks, "avc1.640032", Some(&[1, 0x64, 0, 0x32, 0xff]), 64, 48).unwrap();
		assert_eq!(&out[4..8], b"ftyp");
		let moov = find(&out, b"moov").unwrap();
		let mdat = find(&out, b"mdat").unwrap();
		assert!(moov < mdat, "moov before mdat (fast start)");
		// mdat holds every chunk in order, right after its header
		let media: Vec<u8> = chunks.iter().flat_map(|c| c.data.clone()).collect();
		assert_eq!(&out[mdat + 4..], &media[..]);
		assert_eq!(be32(&out, mdat - 4) as usize, media.len() + 8);
		// stco points at the first sample
		let stco = find(&out, b"stco").unwrap();
		assert_eq!(be32(&out, stco + 12) as usize, mdat + 4);
		// stss lists samples 1 and 4 (key frames 0 and 3)
		let stss = find(&out, b"stss").unwrap();
		assert_eq!((be32(&out, stss + 8), be32(&out, stss + 12), be32(&out, stss + 16)), (2, 1, 4));
		// stsz: five sizes
		let stsz = find(&out, b"stsz").unwrap();
		assert_eq!(be32(&out, stsz + 12), 5);
		assert_eq!((0..5).map(|i| be32(&out, stsz + 16 + 4 * i)).collect::<Vec<_>>(), vec![10, 11, 12, 13, 14]);
		// stts: the samples' durations sum to the last start plus its own duration
		let stts = find(&out, b"stts").unwrap();
		let runs = be32(&out, stts + 8) as usize;
		let total: u32 = (0..runs).map(|r| be32(&out, stts + 12 + 8 * r) * be32(&out, stts + 16 + 8 * r)).sum();
		assert_eq!(total, 166667 + 41667);
		assert!(find(&out, b"ctts").is_none());
		// the box sizes chain up to the file's end
		let mut at = 0usize;
		while at < out.len() {
			at += be32(&out, at) as usize;
		}
		assert_eq!(at, out.len());
		// avcC carries the description unchanged; the sample entry the coded size
		let avcc = find(&out, b"avcC").unwrap();
		assert_eq!(&out[avcc + 4..avcc + 9], &[1, 0x64, 0, 0x32, 0xff]);
		let avc1 = moov + find(&out[moov..], b"avc1").unwrap();
		assert_eq!(&out[avc1 + 4 + 24..avc1 + 4 + 28], &[0, 64, 0, 48]);
	}
}
