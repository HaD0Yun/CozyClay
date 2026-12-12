//! Encode the kernel's top-down RGBA frames with the platform's H.264 encoder.
//! VideoToolbox hands AVC chunks to the kernel muxer. Media Foundation writes
//! an MP4 to memory. The Studio can retry either path using WebCodecs.

#[cfg(any(windows, test))]
mod video_format;
#[cfg(windows)]
mod media_foundation;
#[cfg(windows)]
pub use media_foundation::Encoder;

#[cfg(not(windows))]
use cc_gpu::mp4::Chunk;

/// The page's bit rate (offscreen-export.js `supportedEncoderConfig`): at least 2 Mbit/s, else 0.24 bit a pixel.
#[cfg(any(target_os = "macos", windows, test))]
pub fn bit_rate(width: u32, height: u32, fps: f64) -> u32 {
    (width as f64 * height as f64 * fps * 0.24).round().max(2_000_000.0) as u32
}

/// The page's key frame interval (offscreen-export.js): one key frame every two seconds.
#[cfg(any(target_os = "macos", test))]
pub fn key_interval(fps: f64) -> u32 {
    ((fps * 2.0).round() as u32).max(1)
}

/// The codec string of an AVC decoder configuration record (`avc1.PPCCLL`: profile, compatibility, level), as
/// WebCodecs names the chunks it hands the muxer.
pub fn codec_of(avcc: &[u8]) -> Result<String, String> {
    if avcc.len() < 7 || avcc[0] != 1 {
        return Err("the encoder gave no AVC decoder configuration".into());
    }
    Ok(format!("avc1.{:02x}{:02x}{:02x}", avcc[1], avcc[2], avcc[3]))
}

/// Encoded frames of one video, in order.
#[cfg(not(windows))]
pub struct Encoded {
    pub chunks: Vec<Chunk>,
    pub avcc: Vec<u8>,
}

#[cfg(not(windows))]
impl Encoded {
    pub fn frame_count(&self) -> usize {
        self.chunks.len()
    }

    /// The MP4 file (the kernel's muxer) and the codec string.
    pub fn mp4(self, width: u32, height: u32) -> Result<(Vec<u8>, String), String> {
        let codec = codec_of(&self.avcc)?;
        let bytes = cc_gpu::mp4::mux_mp4(&self.chunks, &codec, Some(&self.avcc), width, height)?;
        Ok((bytes, codec))
    }
}

#[cfg(target_os = "macos")]
pub use mac::Encoder;

#[cfg(not(any(target_os = "macos", windows)))]
pub struct Encoder;

#[cfg(not(any(target_os = "macos", windows)))]
impl Encoder {
    pub fn new(_width: u32, _height: u32, _fps: f64) -> Result<Encoder, String> {
        Err("this system has no video encoder the app can use".into())
    }
    pub fn frame(&mut self, _index: u32, _rgba: &[u8]) -> Result<(), String> {
        unreachable!()
    }
    pub fn finish(self) -> Result<Encoded, String> {
        unreachable!()
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use super::{bit_rate, key_interval, Encoded};
    use cc_gpu::mp4::Chunk;
    use std::ffi::c_void;
    use std::sync::Mutex;

    type CFTypeRef = *const c_void;
    type CFStringRef = *const c_void;
    type CFDictionaryRef = *const c_void;
    type CFMutableDictionaryRef = *mut c_void;
    type CFAllocatorRef = *const c_void;
    type CFIndex = isize;
    type OSStatus = i32;
    type VTSessionRef = *mut c_void;
    type CVPixelBufferRef = *mut c_void;
    type CVPixelBufferPoolRef = *mut c_void;
    type CMSampleBufferRef = *mut c_void;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct CMTime {
        value: i64,
        timescale: i32,
        flags: u32,
        epoch: i64,
    }
    const CM_TIME_VALID: u32 = 1;
    const INVALID: CMTime = CMTime { value: 0, timescale: 0, flags: 0, epoch: 0 };

    const CODEC_H264: u32 = u32::from_be_bytes(*b"avc1");
    const PIXEL_BGRA: u32 = u32::from_be_bytes(*b"BGRA");
    const NUMBER_SINT32: CFIndex = 3;
    const UTF8: u32 = 0x0800_0100;

    type OutputCallback = extern "C" fn(*mut c_void, *mut c_void, OSStatus, u32, CMSampleBufferRef);

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFBooleanTrue: CFTypeRef;
        static kCFBooleanFalse: CFTypeRef;
        static kCFTypeDictionaryKeyCallBacks: c_void;
        static kCFTypeDictionaryValueCallBacks: c_void;
        fn CFRelease(cf: CFTypeRef);
        fn CFNumberCreate(allocator: CFAllocatorRef, kind: CFIndex, value: *const c_void) -> CFTypeRef;
        fn CFDictionaryCreateMutable(allocator: CFAllocatorRef, capacity: CFIndex, keys: *const c_void, values: *const c_void) -> CFMutableDictionaryRef;
        fn CFDictionarySetValue(dict: CFMutableDictionaryRef, key: CFTypeRef, value: CFTypeRef);
        fn CFDictionaryGetValue(dict: CFDictionaryRef, key: CFTypeRef) -> CFTypeRef;
        fn CFStringCreateWithCString(allocator: CFAllocatorRef, text: *const u8, encoding: u32) -> CFStringRef;
        fn CFDataGetLength(data: CFTypeRef) -> CFIndex;
        fn CFDataGetBytePtr(data: CFTypeRef) -> *const u8;
        fn CFArrayGetCount(array: CFTypeRef) -> CFIndex;
        fn CFArrayGetValueAtIndex(array: CFTypeRef, index: CFIndex) -> CFTypeRef;
        fn CFBooleanGetValue(boolean: CFTypeRef) -> u8;
    }

    #[link(name = "CoreVideo", kind = "framework")]
    extern "C" {
        static kCVPixelBufferPixelFormatTypeKey: CFStringRef;
        static kCVPixelBufferWidthKey: CFStringRef;
        static kCVPixelBufferHeightKey: CFStringRef;
        static kCVPixelBufferIOSurfacePropertiesKey: CFStringRef;
        fn CVPixelBufferPoolCreatePixelBuffer(allocator: CFAllocatorRef, pool: CVPixelBufferPoolRef, out: *mut CVPixelBufferRef) -> i32;
        fn CVPixelBufferLockBaseAddress(buffer: CVPixelBufferRef, flags: u64) -> i32;
        fn CVPixelBufferUnlockBaseAddress(buffer: CVPixelBufferRef, flags: u64) -> i32;
        fn CVPixelBufferGetBaseAddress(buffer: CVPixelBufferRef) -> *mut u8;
        fn CVPixelBufferGetBytesPerRow(buffer: CVPixelBufferRef) -> usize;
    }

    #[link(name = "CoreMedia", kind = "framework")]
    extern "C" {
        static kCMFormatDescriptionExtension_SampleDescriptionExtensionAtoms: CFStringRef;
        static kCMSampleAttachmentKey_NotSync: CFStringRef;
        fn CMSampleBufferGetDataBuffer(sbuf: CMSampleBufferRef) -> *mut c_void;
        fn CMSampleBufferGetFormatDescription(sbuf: CMSampleBufferRef) -> *mut c_void;
        fn CMSampleBufferGetSampleAttachmentsArray(sbuf: CMSampleBufferRef, create: u8) -> CFTypeRef;
        fn CMFormatDescriptionGetExtension(desc: *mut c_void, key: CFStringRef) -> CFTypeRef;
        fn CMBlockBufferGetDataLength(buffer: *mut c_void) -> usize;
        fn CMBlockBufferCopyDataBytes(buffer: *mut c_void, offset: usize, length: usize, dest: *mut u8) -> OSStatus;
    }

    #[link(name = "VideoToolbox", kind = "framework")]
    extern "C" {
        static kVTCompressionPropertyKey_RealTime: CFStringRef;
        static kVTCompressionPropertyKey_AllowFrameReordering: CFStringRef;
        static kVTCompressionPropertyKey_ProfileLevel: CFStringRef;
        static kVTProfileLevel_H264_High_AutoLevel: CFStringRef;
        static kVTCompressionPropertyKey_AverageBitRate: CFStringRef;
        static kVTCompressionPropertyKey_MaxKeyFrameInterval: CFStringRef;
        static kVTCompressionPropertyKey_ExpectedFrameRate: CFStringRef;
        static kVTCompressionPropertyKey_ColorPrimaries: CFStringRef;
        static kVTCompressionPropertyKey_TransferFunction: CFStringRef;
        static kVTCompressionPropertyKey_YCbCrMatrix: CFStringRef;
        static kCVImageBufferColorPrimaries_ITU_R_709_2: CFStringRef;
        static kCVImageBufferTransferFunction_ITU_R_709_2: CFStringRef;
        static kCVImageBufferYCbCrMatrix_ITU_R_709_2: CFStringRef;
        static kVTEncodeFrameOptionKey_ForceKeyFrame: CFStringRef;
        fn VTCompressionSessionCreate(
            allocator: CFAllocatorRef,
            width: i32,
            height: i32,
            codec: u32,
            encoder_spec: CFDictionaryRef,
            source_attrs: CFDictionaryRef,
            data_allocator: CFAllocatorRef,
            callback: OutputCallback,
            refcon: *mut c_void,
            out: *mut VTSessionRef,
        ) -> OSStatus;
        fn VTSessionSetProperty(session: VTSessionRef, key: CFStringRef, value: CFTypeRef) -> OSStatus;
        fn VTCompressionSessionPrepareToEncodeFrames(session: VTSessionRef) -> OSStatus;
        fn VTCompressionSessionGetPixelBufferPool(session: VTSessionRef) -> CVPixelBufferPoolRef;
        fn VTCompressionSessionEncodeFrame(session: VTSessionRef, image: CVPixelBufferRef, pts: CMTime, duration: CMTime, props: CFDictionaryRef, frame_refcon: *mut c_void, flags: *mut u32) -> OSStatus;
        fn VTCompressionSessionCompleteFrames(session: VTSessionRef, until: CMTime) -> OSStatus;
        fn VTCompressionSessionInvalidate(session: VTSessionRef);
    }

    /// What the encoder's callback collected: chunks by frame index, the decoder configuration, the first error.
    #[derive(Default)]
    struct Out {
        chunks: Vec<(u32, Vec<u8>, bool)>,
        avcc: Option<Vec<u8>>,
        error: Option<String>,
    }

    extern "C" fn on_output(refcon: *mut c_void, frame: *mut c_void, status: OSStatus, _flags: u32, sample: CMSampleBufferRef) {
        // SAFETY: refcon is the Box<Mutex<Out>> the Encoder keeps alive until the session is invalidated
        let out = unsafe { &*(refcon as *const Mutex<Out>) };
        let Ok(mut out) = out.lock() else { return };
        if status != 0 || sample.is_null() {
            out.error.get_or_insert_with(|| format!("the system encoder refused frame {} (status {status})", frame as usize));
            return;
        }
        unsafe {
            let block = CMSampleBufferGetDataBuffer(sample);
            if block.is_null() {
                out.error.get_or_insert_with(|| format!("the system encoder gave frame {} no data", frame as usize));
                return;
            }
            let len = CMBlockBufferGetDataLength(block);
            let mut data = vec![0u8; len];
            if CMBlockBufferCopyDataBytes(block, 0, len, data.as_mut_ptr()) != 0 {
                out.error.get_or_insert_with(|| "the system encoder's data could not be read".into());
                return;
            }
            let mut key = true;
            let attachments = CMSampleBufferGetSampleAttachmentsArray(sample, 0);
            if !attachments.is_null() && CFArrayGetCount(attachments) > 0 {
                let first = CFArrayGetValueAtIndex(attachments, 0);
                let not_sync = CFDictionaryGetValue(first, kCMSampleAttachmentKey_NotSync);
                key = not_sync.is_null() || CFBooleanGetValue(not_sync) == 0;
            }
            if out.avcc.is_none() {
                let desc = CMSampleBufferGetFormatDescription(sample);
                let atoms = if desc.is_null() { std::ptr::null() } else { CMFormatDescriptionGetExtension(desc, kCMFormatDescriptionExtension_SampleDescriptionExtensionAtoms) };
                if !atoms.is_null() {
                    let name = CFStringCreateWithCString(std::ptr::null(), c"avcC".as_ptr() as *const u8, UTF8);
                    let avcc = CFDictionaryGetValue(atoms, name);
                    CFRelease(name);
                    if !avcc.is_null() {
                        let n = CFDataGetLength(avcc) as usize;
                        out.avcc = Some(std::slice::from_raw_parts(CFDataGetBytePtr(avcc), n).to_vec());
                    }
                }
            }
            out.chunks.push((frame as usize as u32, data, key));
        }
    }

    unsafe fn number(n: i32) -> CFTypeRef {
        CFNumberCreate(std::ptr::null(), NUMBER_SINT32, &n as *const i32 as *const c_void)
    }

    unsafe fn dictionary() -> CFMutableDictionaryRef {
        CFDictionaryCreateMutable(std::ptr::null(), 0, &kCFTypeDictionaryKeyCallBacks as *const c_void, &kCFTypeDictionaryValueCallBacks as *const c_void)
    }

    /// One H.264 video being encoded: frames go in as RGBA rows top first, in order.
    pub struct Encoder {
        session: VTSessionRef,
        out: Box<Mutex<Out>>,
        width: u32,
        height: u32,
        fps: f64,
        key_every: u32,
        force_key: CFMutableDictionaryRef,
        sent: u32,
    }

    // the session is used from the one thread that owns the Encoder; the callback's state is behind a Mutex
    unsafe impl Send for Encoder {}

    impl Encoder {
        pub fn new(width: u32, height: u32, fps: f64) -> Result<Encoder, String> {
            if width == 0 || height == 0 || !(fps > 0.0) {
                return Err(format!("a video of {width} x {height} at {fps} frames a second"));
            }
            let out: Box<Mutex<Out>> = Box::default();
            unsafe {
                let source = dictionary();
                for (key, value) in [(kCVPixelBufferPixelFormatTypeKey, PIXEL_BGRA as i32), (kCVPixelBufferWidthKey, width as i32), (kCVPixelBufferHeightKey, height as i32)] {
                    let n = number(value);
                    CFDictionarySetValue(source, key, n);
                    CFRelease(n);
                }
                let surface = dictionary();
                CFDictionarySetValue(source, kCVPixelBufferIOSurfacePropertiesKey, surface as CFTypeRef);
                CFRelease(surface as CFTypeRef);
                let mut session: VTSessionRef = std::ptr::null_mut();
                let status = VTCompressionSessionCreate(std::ptr::null(), width as i32, height as i32, CODEC_H264, std::ptr::null(), source as CFDictionaryRef, std::ptr::null(), on_output, &*out as *const Mutex<Out> as *mut c_void, &mut session);
                CFRelease(source as CFTypeRef);
                if status != 0 || session.is_null() {
                    return Err(format!("the system's H.264 encoder did not open (status {status})"));
                }
                let key_every = key_interval(fps);
                let rate = number(bit_rate(width, height, fps) as i32);
                let keys = number(key_every as i32);
                let fps_n = number(fps.round() as i32);
                let set: [(CFStringRef, CFTypeRef); 9] = [
                    (kVTCompressionPropertyKey_RealTime, kCFBooleanFalse),
                    (kVTCompressionPropertyKey_AllowFrameReordering, kCFBooleanFalse),
                    (kVTCompressionPropertyKey_ProfileLevel, kVTProfileLevel_H264_High_AutoLevel),
                    (kVTCompressionPropertyKey_AverageBitRate, rate),
                    (kVTCompressionPropertyKey_MaxKeyFrameInterval, keys),
                    (kVTCompressionPropertyKey_ExpectedFrameRate, fps_n),
                    (kVTCompressionPropertyKey_ColorPrimaries, kCVImageBufferColorPrimaries_ITU_R_709_2),
                    (kVTCompressionPropertyKey_TransferFunction, kCVImageBufferTransferFunction_ITU_R_709_2),
                    (kVTCompressionPropertyKey_YCbCrMatrix, kCVImageBufferYCbCrMatrix_ITU_R_709_2),
                ];
                let mut refused = None;
                for (i, (key, value)) in set.iter().enumerate() {
                    let s = VTSessionSetProperty(session, *key, *value);
                    // reordering off and the profile are what the muxer needs; the others are the page's settings
                    if s != 0 && i <= 2 {
                        refused = Some(format!("the system's H.264 encoder refused a setting it needs (status {s})"));
                    }
                }
                for n in [rate, keys, fps_n] {
                    CFRelease(n);
                }
                let force_key = dictionary();
                CFDictionarySetValue(force_key, kVTEncodeFrameOptionKey_ForceKeyFrame, kCFBooleanTrue);
                let encoder = Encoder { session, out, width, height, fps, key_every, force_key, sent: 0 };
                if let Some(why) = refused {
                    return Err(why);
                }
                let s = VTCompressionSessionPrepareToEncodeFrames(session);
                if s != 0 {
                    return Err(format!("the system's H.264 encoder could not get ready (status {s})"));
                }
                Ok(encoder)
            }
        }

        /// The next frame: RGBA rows top first, `width * height * 4` bytes.
        pub fn frame(&mut self, index: u32, rgba: &[u8]) -> Result<(), String> {
            let (w, h) = (self.width as usize, self.height as usize);
            if rgba.len() != w * h * 4 {
                return Err(format!("frame {index} has {} bytes, a {w} x {h} frame {}", rgba.len(), w * h * 4));
            }
            if let Some(e) = self.out.lock().ok().and_then(|o| o.error.clone()) {
                return Err(e);
            }
            unsafe {
                let pool = VTCompressionSessionGetPixelBufferPool(self.session);
                if pool.is_null() {
                    return Err("the system encoder has no picture buffers".into());
                }
                let mut buffer: CVPixelBufferRef = std::ptr::null_mut();
                if CVPixelBufferPoolCreatePixelBuffer(std::ptr::null(), pool, &mut buffer) != 0 || buffer.is_null() {
                    return Err(format!("frame {index}: no picture buffer"));
                }
                CVPixelBufferLockBaseAddress(buffer, 0);
                let base = CVPixelBufferGetBaseAddress(buffer);
                let stride = CVPixelBufferGetBytesPerRow(buffer);
                for y in 0..h {
                    let row = std::slice::from_raw_parts_mut(base.add(y * stride), w * 4);
                    let from = &rgba[y * w * 4..(y + 1) * w * 4];
                    for (d, s) in row.chunks_exact_mut(4).zip(from.chunks_exact(4)) {
                        d[0] = s[2];
                        d[1] = s[1];
                        d[2] = s[0];
                        d[3] = s[3];
                    }
                }
                CVPixelBufferUnlockBaseAddress(buffer, 0);
                // the page's stamps: microseconds, index * 1e6 / fps rounded
                let pts = CMTime { value: (self.sent as f64 * 1_000_000.0 / self.fps).round() as i64, timescale: 1_000_000, flags: CM_TIME_VALID, epoch: 0 };
                let duration = CMTime { value: (1_000_000.0 / self.fps).round() as i64, timescale: 1_000_000, flags: CM_TIME_VALID, epoch: 0 };
                let props = if self.sent % self.key_every == 0 { self.force_key as CFDictionaryRef } else { std::ptr::null() };
                let status = VTCompressionSessionEncodeFrame(self.session, buffer, pts, duration, props, self.sent as usize as *mut c_void, std::ptr::null_mut());
                CFRelease(buffer as CFTypeRef);
                if status != 0 {
                    return Err(format!("frame {index}: the system encoder refused it (status {status})"));
                }
            }
            self.sent += 1;
            Ok(())
        }

        /// Waits for every frame and answers the chunks in order with the decoder configuration.
        pub fn finish(self) -> Result<Encoded, String> {
            unsafe {
                let s = VTCompressionSessionCompleteFrames(self.session, INVALID);
                if s != 0 {
                    return Err(format!("the system encoder did not finish (status {s})"));
                }
            }
            let mut out = std::mem::take(&mut *self.out.lock().map_err(|_| "the encoder's output was lost")?);
            if let Some(e) = out.error {
                return Err(e);
            }
            out.chunks.sort_by_key(|c| c.0);
            if out.chunks.len() != self.sent as usize {
                return Err(format!("the system encoder gave {} frames for {}", out.chunks.len(), self.sent));
            }
            let avcc = out.avcc.ok_or("the system encoder gave no AVC decoder configuration")?;
            let step = 1_000_000.0 / self.fps;
            let chunks = out.chunks.into_iter().map(|(i, data, key)| Chunk { data, key, timestamp_us: (i as f64 * step).round(), duration_us: step.round() }).collect();
            Ok(Encoded { chunks, avcc })
        }
    }

    impl Drop for Encoder {
        fn drop(&mut self) {
            unsafe {
                VTCompressionSessionInvalidate(self.session);
                CFRelease(self.session as CFTypeRef);
                CFRelease(self.force_key as CFTypeRef);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_the_pages() {
        assert_eq!(bit_rate(1920, 1080, 24.0), 11_943_936);
        assert_eq!(bit_rate(320, 180, 24.0), 2_000_000);
        assert_eq!(key_interval(24.0), 48);
        assert_eq!(key_interval(0.2), 1);
        assert_eq!(codec_of(&[1, 0x64, 0, 0x32, 0xff, 0xe1]).is_err(), true);
        assert_eq!(codec_of(&[1, 0x64, 0, 0x28, 0xff, 0xe1, 0]).unwrap(), "avc1.640028");
    }

    /// A short video of plain frames through the system encoder and the kernel's muxer (macOS only).
    #[cfg(target_os = "macos")]
    #[test]
    fn the_system_encoder_makes_an_mp4() {
        let (w, h) = (320, 180);
        let mut enc = Encoder::new(w, h, 24.0).expect("encoder");
        for i in 0..30u32 {
            let rgba: Vec<u8> = (0..w * h).flat_map(|p| [(p % 256) as u8, (i * 8) as u8, 128, 255]).collect();
            enc.frame(i, &rgba).unwrap();
        }
        let done = enc.finish().unwrap();
        assert_eq!(done.chunks.len(), 30);
        assert!(done.chunks[0].key);
        assert!(done.chunks.iter().filter(|c| c.key).count() == 1, "one key frame in 30 at 24 fps");
        let (mp4, codec) = done.mp4(w, h).unwrap();
        assert!(codec.starts_with("avc1.64"), "{codec}");
        assert_eq!(&mp4[4..8], b"ftyp");
    }
}
