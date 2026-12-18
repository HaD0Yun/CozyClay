//! Frame conversion and validation for the Windows system encoder. Keep this
//! independent of COM so it can run against the kernel muxer on every platform.

/// Top-down RGBA to video-range BT.709 NV12. The chroma plane holds one
/// interleaved UV pair per 2x2 block. Average all four pixels before rounding.
pub fn nv12(rgba: &[u8], width: usize, height: usize, dst: &mut [u8]) -> Result<(), &'static str> {
    let pixels = width.checked_mul(height).ok_or("frame too large")?;
    if width == 0
        || height == 0
        || width % 2 != 0
        || height % 2 != 0
        || pixels.checked_mul(4) != Some(rgba.len())
        || dst.len() != pixels + pixels / 2
    {
        return Err("invalid NV12 dimensions or pixel buffer");
    }
    let (luma, uv) = dst.split_at_mut(pixels);
    // Convert two rows while they're hot. Separate the linear luma pass
    // from the 2x2 chroma sums so the compiler can vectorize the former.
    for ((rows, y), out) in rgba
        .chunks_exact(8 * width)
        .zip(luma.chunks_exact_mut(2 * width))
        .zip(uv.chunks_exact_mut(width))
    {
        // Luma fits in 16 bits even at white, including the range offset and rounding.
        for (sample, rgb) in y.iter_mut().zip(rows.as_chunks::<4>().0) {
            let rgb = u32::from_le_bytes(*rgb);
            let r = (rgb & 255) as u16;
            let g = (rgb >> 8 & 255) as u16;
            let b = (rgb >> 16 & 255) as u16;
            *sample = ((47 * r + 157 * g + 16 * b + (16 << 8) + 128) >> 8) as u8;
        }
        let (top, bottom) = rows.split_at(4 * width);
        let pairs = top.as_chunks::<8>().0.iter().zip(bottom.as_chunks::<8>().0);
        for ((p, q), uv) in pairs.zip(out.as_chunks_mut::<2>().0) {
            let sum = |i: usize| p[i] as i32 + p[i + 4] as i32 + q[i] as i32 + q[i + 4] as i32;
            let (r, g, b) = (sum(0), sum(1), sum(2));
            uv[0] = (128 + ((-26 * r - 86 * g + 112 * b + 512) >> 10)) as u8;
            uv[1] = (128 + ((112 * r - 102 * g - 10 * b + 512) >> 10)) as u8;
        }
    }
    Ok(())
}

fn be_u32(data: &[u8]) -> Option<u32> {
    Some(u32::from_be_bytes(data.get(..4)?.try_into().ok()?))
}

/// Walk box boundaries, including 64-bit sizes. Never search compressed
/// video bytes for strings that happen to resemble track metadata.
fn child<'a>(mut parent: &'a [u8], name: &[u8; 4]) -> Option<&'a [u8]> {
    while !parent.is_empty() {
        let (size, header) = match be_u32(parent)? {
            0 => (parent.len(), 8),
            1 => (
                usize::try_from(u64::from_be_bytes(parent.get(8..16)?.try_into().ok()?)).ok()?,
                16,
            ),
            n => (n as usize, 8),
        };
        let payload = parent.get(header..size)?;
        if parent.get(4..8)? == name {
            return Some(payload);
        }
        parent = parent.get(size..)?;
    }
    None
}

/// One video track, as configured by the sink writer. Check the encoded
/// sample count and read the profile and level the encoder actually chose.
pub fn movie_info(mp4: &[u8]) -> Option<(String, usize)> {
    let mut table = mp4;
    for kind in [b"moov", b"trak", b"mdia", b"minf", b"stbl"] {
        table = child(table, kind)?;
    }
    let count = be_u32(child(table, b"stsz")?.get(8..)?)? as usize;
    let entry = child(child(table, b"stsd")?.get(8..)?, b"avc1")?;
    let codec = super::codec_of(child(entry.get(78..)?, b"avcC")?).ok()?;
    Some((codec, count))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_gpu::mp4::{mux_mp4, Chunk};

    #[test]
    fn nv12_preserves_rows_and_averages_chroma() {
        let mut out = [0; 6];
        let mut input = [
            0, 0, 0, 255, 255, 255, 255, 255, 255, 0, 0, 255, 255, 0, 0, 255,
        ];
        nv12(&input, 2, 2, &mut out).unwrap();
        assert_eq!(out, [16, 235, 63, 63, 115, 184]);
        input.fill(255);
        nv12(&input, 2, 2, &mut out).unwrap();
        assert_eq!(out, [235, 235, 235, 235, 128, 128]);
        assert!(nv12(&input, 1, 4, &mut out).is_err());
        assert!(nv12(&input[..10], 2, 2, &mut out).is_err());
        assert!(nv12(&input, 2, 2, &mut out[..5]).is_err());
    }

    #[test]
    fn nv12_keeps_chroma_blocks_and_rounding_across_row_boundaries() {
        // The width is even but not a multiple of any vector width.
        let (w, h) = (18, 6);
        let rgba: Vec<_> = (0..w * h * 4).map(|n| (n * 73 + n / 11) as u8).collect();
        let mut image = vec![0; w * h * 3 / 2];
        nv12(&rgba, w, h, &mut image).unwrap();
        let (y, uv) = image.split_at(w * h);
        for (i, sample) in y.iter().enumerate() {
            let channel = |c: usize| rgba[4 * i + c] as i32;
            let luma = 47 * channel(0) + 157 * channel(1) + 16 * channel(2);
            assert_eq!(*sample as i32, 16 + ((luma + 128) >> 8));
        }
        for (block, pair) in uv.chunks_exact(2).enumerate() {
            let first = (block / (w / 2)) * 2 * w + block % (w / 2) * 2;
            let sum = |c: usize| [0, 1, w, w + 1].map(|i| rgba[4 * (first + i) + c] as i32).iter().sum::<i32>();
            let (r, g, b) = (sum(0), sum(1), sum(2));
            assert_eq!(pair[0] as i32, 128 + ((-26 * r - 86 * g + 112 * b + 512) >> 10));
            assert_eq!(pair[1] as i32, 128 + ((112 * r - 102 * g - 10 * b + 512) >> 10));
        }
    }

    #[test]
    fn only_the_video_track_identifies_the_codec_and_sample_count() {
        let chunk = Chunk {
            data: b"avcCstsz".to_vec(),
            key: true,
            timestamp_us: 0.0,
            duration_us: 40000.0,
        };
        let avcc = [1, 100, 0, 40, 255, 225, 0];
        let mp4 = mux_mp4(&[chunk], "avc1.640028", Some(&avcc), 320, 180).unwrap();
        assert_eq!(movie_info(&mp4), Some(("avc1.640028".into(), 1)));
        assert_eq!(movie_info(&mp4[..mp4.len() / 2]), None);
        assert_eq!(child(&[0, 0, 0, 4, 1, 2, 3, 4], b"test"), None);
    }
}
