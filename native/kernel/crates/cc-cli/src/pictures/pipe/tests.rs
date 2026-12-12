use super::*;
use cc_gpu::capture::RawSink;
use std::rc::Rc;
use std::sync::mpsc::channel;
use std::time::Duration;

fn image(n: u8) -> Pixels {
	Pixels { width: 1, height: 1, rgba: vec![n; 4] }
}

fn io(error: GpuError) -> KernelError {
	KernelError::new(ErrorCode::Io, error.0)
}

/// Like a native encoder that must stay on the thread that opened it.
struct Check {
	owner: Rc<std::thread::ThreadId>,
	release: Receiver<()>,
	raw: RawSink<Vec<u8>>,
}

impl VideoSink for Check {
	fn begin(&mut self, w: u32, h: u32, rate: f32, n: u32) -> Result<(), GpuError> {
		self.raw.begin(w, h, rate, n)
	}
	fn frame(&mut self, index: u32, pixels: &Pixels) -> Result<(), GpuError> {
		assert_eq!(*self.owner, std::thread::current().id());
		if index == 0 {
			// The producer must be able to prepare frame 1 before frame 0 finishes.
			self.release.recv_timeout(Duration::from_secs(5)).unwrap();
		}
		self.raw.frame(index, pixels)
	}
	fn end(&mut self) -> Result<(), GpuError> {
		self.raw.end()
	}
}

#[test]
fn ordered_images_return_their_storage_and_finish_on_the_encoder_thread() {
	let (ready, release) = channel();
	let device = std::thread::current().id();
	let (_, bytes) = encode(
		|| Ok(Check { owner: Rc::new(std::thread::current().id()), release, raw: RawSink::new(Vec::new()) }),
		|sink| {
			assert_ne!(*sink.owner, device);
			assert_eq!(*sink.owner, std::thread::current().id());
			Ok(sink.raw.out)
		},
		|sink| {
			sink.begin(1, 1, 24.0, 3).map_err(io)?;
			let first = image(1);
			let addr = first.rgba.as_ptr();
			let mut second = sink.submit(0, first).map_err(io)?;
			second.rgba.resize(4, 2);
			ready.send(()).unwrap();
			let mut last = sink.submit(1, second).map_err(io)?;
			assert_eq!(last.rgba.as_ptr(), addr);
			last.rgba.fill(3);
			sink.submit(2, last).map_err(io)?;
			sink.end().map_err(io)
		},
	).unwrap();
	assert_eq!(bytes, [1u8; 4].into_iter().chain([2; 4]).chain([3; 4]).collect::<Vec<_>>());
}

fn raw() -> Result<RawSink<Vec<u8>>, String> {
	Ok(RawSink::new(Vec::new()))
}

#[test]
fn a_refused_frame_cancels_without_finalizing_or_waiting_for_the_rest() {
	let error = encode(raw, |_| -> Result<(), String> { panic!("partial output") }, |sink| {
		sink.begin(1, 1, 24.0, 2).map_err(io)?;
		sink.submit(0, image(7)).map_err(io)?;
		Err::<(), _>(KernelError::new(ErrorCode::NotFound, "no shot"))
	}).unwrap_err();
	assert_eq!(error.code, ErrorCode::NotFound);
	assert_eq!(error.message, "no shot");
}

#[test]
fn encoder_failures_keep_the_original_reason_at_every_boundary() {
	let draw = |sink: &mut dyn VideoSink| {
		sink.begin(1, 1, 24.0, 1).map_err(io)?;
		sink.frame(0, &image(1)).map_err(io)?;
		sink.end().map_err(io)
	};
	let err = encode(|| Err::<RawSink<Vec<u8>>, _>("open".into()), |_| Ok(()), draw).unwrap_err();
	assert_eq!(err.message, "open");
	let err = encode(raw, |_| Ok(()), |sink| {
		sink.begin(1, 1, 24.0, 1).map_err(io)?;
		sink.submit(1, image(1)).map_err(io)?;
		sink.end().map_err(io)
	}).unwrap_err();
	assert!(err.message.contains("out of order"));
	let err = encode(raw, |_| Err::<(), _>("finish".into()), draw).unwrap_err();
	assert_eq!(err.message, "finish");
}
