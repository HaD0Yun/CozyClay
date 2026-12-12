//! Overlap native readback with hashing and encoding. Rendezvous on the
//! next frame, so even a blocked encoder holds at most one full image while
//! the GPU thread prepares the other. Neither side copies an RGBA frame.
use cc_doc::{ErrorCode, KernelError, KernelResult};
use cc_gpu::frame::{GpuError, Pixels, VideoSink};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};

enum Input {
	Begin { width: u32, height: u32, fps: f32, frames: u32 },
	Frame(u32, Pixels),
	End,
}

struct Pipe {
	input: SyncSender<Input>,
	buffers: Receiver<Pixels>,
}

fn closed<T>(_: T) -> GpuError {
	GpuError("the video encoder stopped".into())
}

impl VideoSink for Pipe {
	fn begin(&mut self, width: u32, height: u32, fps: f32, frames: u32) -> Result<(), GpuError> {
		self.input.send(Input::Begin { width, height, fps, frames }).map_err(closed)
	}
	fn frame(&mut self, index: u32, pixels: &Pixels) -> Result<(), GpuError> {
		self.submit(index, pixels.clone()).map(drop)
	}
	fn submit(&mut self, index: u32, pixels: Pixels) -> Result<Pixels, GpuError> {
		self.input.send(Input::Frame(index, pixels)).map_err(closed)?;
		self.buffers.recv().map_err(closed)
	}
	fn end(&mut self) -> Result<(), GpuError> {
		self.input.send(Input::End).map_err(closed)
	}
}

fn consume<S: VideoSink>(mut sink: S, inputs: Receiver<Input>, recycle: SyncSender<Pixels>) -> Result<Option<S>, String> {
	for input in inputs {
		let spare = match input {
			Input::Begin { width, height, fps, frames } => {
				sink.begin(width, height, fps, frames).map_err(|e| e.0)?;
				Pixels { width, height, rgba: Vec::new() }
			}
			Input::Frame(index, pixels) => {
				sink.frame(index, &pixels).map_err(|e| e.0)?;
				pixels
			}
			Input::End => {
				sink.end().map_err(|e| e.0)?;
				return Ok(Some(sink));
			}
		};
		if recycle.send(spare).is_err() {
			break;
		}
	}
	// The renderer refused a frame. Do not finish a partial stream.
	Ok(None)
}

pub(super) fn encode<S: VideoSink, T: Send, R>(
	open: impl FnOnce() -> Result<S, String> + Send,
	finish: impl FnOnce(S) -> Result<T, String> + Send,
	draw: impl FnOnce(&mut dyn VideoSink) -> KernelResult<R>,
) -> KernelResult<(R, T)> {
	let io = |msg: String| KernelError::new(ErrorCode::Io, msg);
	std::thread::scope(|scope| {
		let (input, receive) = sync_channel(0);
		let (recycle, buffers) = sync_channel(1);
		let worker = std::thread::Builder::new().name("video-encode".into()).spawn_scoped(scope, move || {
			consume(open()?, receive, recycle)?.map(finish).transpose()
		}).map_err(|e| io(e.to_string()))?;
		// Closing both channels before joining also unblocks a worker
		// waiting for the next frame after a draw or source error.
		let report = draw(&mut Pipe { input, buffers });
		let result = worker.join().map_err(|_| io("video encoder panicked".into()))?.map_err(io)?;
		Ok((report?, result.ok_or_else(|| io("video ended without a final frame".into()))?))
	})
}

#[cfg(test)]
mod tests;
