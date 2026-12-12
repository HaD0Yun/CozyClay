use super::*;

#[test]
fn read_back_each_frame_of_the_system_mp4() -> MediaResult<()> {
    let (width, height, fps) = (320, 180, 24.0);
    let mut encoder = Encoder::new(width, height, fps)?;
    for i in 0..30u32 {
        let mut rgba = vec![255; (width * height * 4) as usize];
        // From black to near white at the top, with the reverse at the bottom.
        for (n, pixel) in rgba.chunks_exact_mut(4).enumerate() {
            let value = (i * 8) as u8;
            pixel[..3].fill(if n < (width * height / 2) as usize {
                value
            } else {
                255 - value
            });
        }
        encoder.frame(i, &rgba)?;
    }
    let encoded = encoder.finish()?;
    assert_eq!(encoded.frame_count(), 30);
    let (bytes, codec) = encoded.mp4(width, height)?;
    assert!(codec.starts_with("avc1."), "{codec}");

    // Reopen just the finished bytes. An incomplete stream or broken sample
    // table can advertise the right count while failing to decode.
    let runtime = Runtime::start()?;
    unsafe {
        let output = CreateStreamOnHGlobal(Default::default(), true)?;
        let mut written = 0;
        output
            .Write(
                bytes.as_ptr().cast(),
                bytes.len() as u32,
                Some(&mut written),
            )
            .ok()?;
        assert_eq!(written as usize, bytes.len());
        output.Seek(0, STREAM_SEEK_SET, None)?;
        let stream = runtime.byte_stream(&output)?;
        let reader = runtime.reader(&stream)?;
        let track = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        let native = reader.GetNativeMediaType(track, 0)?;
        assert_eq!(native.GetUINT64(&MF_MT_FRAME_SIZE)?, pair(width, height));
        let decoded = runtime.media_type()?;
        decoded.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        decoded.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
        reader.SetCurrentMediaType(track, None, &decoded)?;

        let mut frames = 0;
        for _ in 0..64 {
            let mut sample = None;
            let mut stamp = 0;
            let mut flags = 0;
            reader.ReadSample(
                track,
                0,
                None,
                Some(&mut flags),
                Some(&mut stamp),
                Some(&mut sample),
            )?;
            assert_eq!(flags & MF_SOURCE_READERF_ERROR.0 as u32, 0);
            if let Some(sample) = sample {
                assert!(
                    (stamp - time(frames, fps)).abs() < 10_000,
                    "time {stamp} at {frames}"
                );
                let buffer = sample.ConvertToContiguousBuffer()?;
                let mut ptr = std::ptr::null_mut();
                let mut len = 0;
                buffer.Lock(&mut ptr, None, Some(&mut len))?;
                let levels = if ptr.is_null() || len < width * height {
                    None
                } else {
                    let pixels = std::slice::from_raw_parts(ptr, len as usize);
                    Some((pixels[32], pixels[((height - 8) * width + 32) as usize]))
                };
                buffer.Unlock()?;
                let (top, bottom) = levels.expect("decoded luma plane");
                let value = (frames * 8 * 219 / 255) as i32;
                assert!(
                    (top as i32 - (16 + value)).abs() <= 6,
                    "top {top} at {frames}"
                );
                assert!(
                    (bottom as i32 - (235 - value)).abs() <= 6,
                    "bottom {bottom} at {frames}"
                );
                frames += 1;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                assert_eq!(frames, 30);
                return Ok(());
            }
        }
    }
    Err("did not reach the end of the video".into())
}
