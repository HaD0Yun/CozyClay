//! Windows H.264 export into a temporary MP4. The system chooses
//! an available hardware or software encoder. The page never supplies a path.
mod api;

use super::video_format::{movie_info, nv12};
use api::{Result as MediaResult, Runtime};
use std::fs;
use std::path::PathBuf;
use windows::core::GUID;
use windows::Win32::Media::MediaFoundation::*;

// Give the MP4 sink a real, seekable file. Own the directory exclusively,
// and remove only our own file on success, cancellation or an encoder error.
struct MovieFile(PathBuf);

impl MovieFile {
    fn create() -> MediaResult<Self> {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).map_err(|e| format!("temporary movie name: {e}"))?;
        let id = u128::from_le_bytes(bytes);
        let dir = std::env::temp_dir().join(format!("cozyclay-{id:032x}"));
        fs::create_dir(&dir)?;
        Ok(Self(dir.join("video.mp4")))
    }
}

impl Drop for MovieFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
        if let Some(parent) = self.0.parent() {
            let _ = fs::remove_dir(parent);
        }
    }
}

pub struct Encoder {
    writer: IMFSinkWriter,
    output: MovieFile,
    track: u32,
    width: u32,
    height: u32,
    fps: f64,
    // Drop after all of the COM objects.
    runtime: Runtime,
}

pub struct Encoded {
    bytes: Vec<u8>,
    codec: String,
    count: usize,
}

impl Encoded {
    pub fn frame_count(&self) -> usize {
        self.count
    }

    pub fn mp4(self, _width: u32, _height: u32) -> Result<(Vec<u8>, String), String> {
        Ok((self.bytes, self.codec))
    }
}

fn pair(a: u32, b: u32) -> u64 {
    (u64::from(a) << 32) | u64::from(b)
}

// Media Foundation expresses sample times in units of 100 ns. Round absolute
// times, so duration errors never accumulate across fractional frame rates.
fn time(index: u64, fps: f64) -> i64 {
    (index as f64 * 10_000_000.0 / fps).round() as i64
}

fn format(
    runtime: &Runtime,
    subtype: &GUID,
    width: u32,
    height: u32,
    fps: f64,
) -> MediaResult<IMFMediaType> {
    let media = runtime.media_type()?;
    let ratio = if fps.fract() == 0.0 {
        pair(fps as u32, 1)
    } else {
        pair((fps * 1000.0).round() as u32, 1000)
    };
    unsafe {
        media.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        media.SetGUID(&MF_MT_SUBTYPE, subtype)?;
        media.SetUINT64(&MF_MT_FRAME_SIZE, pair(width, height))?;
        media.SetUINT64(&MF_MT_FRAME_RATE, ratio)?;
        media.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?;
        media.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        media.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
        media.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
        media.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
        media.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
    }
    Ok(media)
}

impl Encoder {
    pub fn new(width: u32, height: u32, fps: f64) -> Result<Self, String> {
        if ![width, height]
            .iter()
            .all(|d| (2..=8192).contains(d) && d % 2 == 0)
        {
            return Err("H.264 needs even dimensions between 2 and 8192".into());
        }
        if !(0.001..=1_000_000.0).contains(&fps) {
            return Err("invalid Media Foundation frame rate".into());
        }
        Self::open(width, height, fps).map_err(|e| format!("cannot start Media Foundation: {e}"))
    }

    fn open(width: u32, height: u32, fps: f64) -> MediaResult<Self> {
        let runtime = Runtime::start().map_err(|e| format!("initialize runtime: {e}"))?;
        let output = MovieFile::create()?;
        let attrs = runtime.attributes()?;
        unsafe {
            attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1)?;
            let writer = runtime
                .writer(&output.0, &attrs)
                .map_err(|e| format!("open MP4 writer: {e}"))?;
            let h264 = format(&runtime, &MFVideoFormat_H264, width, height, fps)?;
            h264.SetUINT32(&MF_MT_AVG_BITRATE, super::bit_rate(width, height, fps))?;
            let track = writer
                .AddStream(&h264)
                .map_err(|e| format!("add H.264 stream: {e}"))?;
            let input = format(&runtime, &MFVideoFormat_NV12, width, height, fps)?;
            writer
                .SetInputMediaType(track, &input, None)
                .map_err(|e| format!("connect NV12 input: {e}"))?;
            writer
                .BeginWriting()
                .map_err(|e| format!("begin encoding: {e}"))?;
            Ok(Self {
                writer,
                output,
                track,
                width,
                height,
                fps,
                runtime,
            })
        }
    }

    pub fn frame(&mut self, index: u32, rgba: &[u8]) -> Result<(), String> {
        self.write(index.into(), rgba)
            .map_err(|e| format!("cannot encode frame {index}: {e}"))
    }

    fn write(&self, index: u64, rgba: &[u8]) -> MediaResult<()> {
        let length = self.width * self.height * 3 / 2;
        let buffer = self.runtime.buffer(length)?;
        unsafe {
            let mut dst = std::ptr::null_mut();
            let mut capacity = 0;
            buffer.Lock(&mut dst, Some(&mut capacity), None)?;
            // The lock grants exclusive access until Unlock. Always release it,
            // including when the caller gave us a mismatched frame.
            let converted = if dst.is_null() || capacity < length {
                Err("invalid Media Foundation buffer")
            } else {
                let bytes = std::slice::from_raw_parts_mut(dst, length as usize);
                nv12(rgba, self.width as usize, self.height as usize, bytes)
            };
            buffer.Unlock()?;
            converted?;
            buffer.SetCurrentLength(length)?;
            let sample = self.runtime.sample()?;
            sample.AddBuffer(&buffer)?;
            let start = time(index, self.fps);
            sample.SetSampleTime(start)?;
            sample.SetSampleDuration(time(index + 1, self.fps) - start)?;
            self.writer.WriteSample(self.track, &sample)?;
        }
        Ok(())
    }

    pub fn finish(self) -> Result<Encoded, String> {
        self.finalize()
            .map_err(|e| format!("cannot finish Media Foundation video: {e}"))
    }

    fn finalize(self) -> MediaResult<Encoded> {
        unsafe { self.writer.Finalize()? };
        drop(self.writer);
        let bytes = fs::read(&self.output.0)?;
        let (codec, count) = movie_info(&bytes).ok_or("no H.264 video track in the MP4")?;
        Ok(Encoded {
            bytes,
            codec,
            count,
        })
    }
}

#[cfg(test)]
mod tests;
