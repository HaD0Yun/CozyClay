//! A drawing thread keeps one sample buffer for all its frames and draws again only the ground boxes covered when
//! the lens is the last frame's: the bytes must be the ones a fresh buffer gives (`render`, one frame alone), on any
//! number of threads, for moving and still cameras, through shot changes and gaps. The raw video is those pixels
//! without alpha, in frame order; a sink that stops taking bytes and a frame that cannot be drawn end it with an
//! error, not a hang.

use cc_doc::model::Document;
use cc_doc::ErrorCode;
use cc_render::{encode_png, render, render_frames_threaded, render_video, RenderRequest, View};

fn fixture(name: &str) -> Document {
	Document::parse(&std::fs::read_to_string(format!("{}/../../fixtures/{name}.cclayproject", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap()
}

fn alone(doc: &Document, view: &View, frame: u32, width: u32, height: u32) -> Vec<u8> {
	render(doc, &RenderRequest { view: view.clone(), frame, width, height }).unwrap().rgba
}

fn scratch(name: &str) -> String {
	let dir = std::env::temp_dir().join(format!("cc-render-reuse-{}-{name}", std::process::id()));
	let _ = std::fs::remove_dir_all(&dir);
	dir.to_string_lossy().into_owned()
}

#[test]
fn a_reused_buffer_draws_what_a_fresh_one_draws() {
	// 03: four shots, cameras that move and hold; 05: frames between shots; plan: a fit that follows the cast
	for (name, view, from, to) in [("03-multi-shot", View::Timeline, 50, 140), ("05-overlap-gap", View::Timeline, 110, 170), ("01-sit-walk", View::Plan, 0, 60)] {
		let doc = fixture(name);
		for threads in [1, 3] {
			let dir = scratch(&format!("{name}-{threads}"));
			let files = render_frames_threaded(&doc, &view, from, to, 96, 54, &dir, threads).unwrap();
			for (k, file) in files.iter().enumerate() {
				let fresh = encode_png(&render(&doc, &RenderRequest { view: view.clone(), frame: from + k as u32, width: 96, height: 54 }).unwrap());
				assert!(std::fs::read(file).unwrap() == fresh, "{name} frame {} on {threads} threads", from + k as u32);
			}
			let _ = std::fs::remove_dir_all(&dir);
		}
	}
}

#[test]
fn raw_video_is_the_frames_without_alpha_in_order() {
	let doc = fixture("03-multi-shot");
	let (from, to, width, height) = (40, 75, 64, 36);
	let mut want = Vec::new();
	for frame in from..=to {
		for px in alone(&doc, &View::Timeline, frame, width, height).chunks(4) {
			want.extend_from_slice(&px[..3]);
		}
	}
	for threads in [1, 2, 5, 0] {
		let mut got = Vec::new();
		assert_eq!(render_video(&doc, &View::Timeline, from, to, width, height, threads, &mut got).unwrap(), to - from + 1);
		assert!(got == want, "{threads} threads");
	}
}

/// Takes `room` bytes, then refuses.
struct Full {
	room: usize,
}

impl std::io::Write for Full {
	fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
		if self.room == 0 {
			return Err(std::io::Error::new(std::io::ErrorKind::BrokenPipe, "closed"));
		}
		let n = bytes.len().min(self.room);
		self.room -= n;
		Ok(n)
	}
	fn flush(&mut self) -> std::io::Result<()> {
		Ok(())
	}
}

#[test]
fn a_sink_that_stops_or_a_frame_that_fails_ends_the_video() {
	let doc = fixture("03-multi-shot");
	for threads in [1, 4] {
		let error = render_video(&doc, &View::Timeline, 0, 200, 64, 36, threads, &mut Full { room: 64 * 36 * 3 * 5 + 7 }).unwrap_err();
		assert_eq!(error.code, ErrorCode::Io, "{threads} threads");
		// no shot owns frame 240: the frames before it are written, then the frame's own error
		let mut got = Vec::new();
		let error = render_video(&doc, &View::ShotAtFrame, 230, 250, 64, 36, threads, &mut got).unwrap_err();
		assert_eq!(error.code, ErrorCode::NotFound, "{threads} threads");
		assert_eq!(got.len(), 64 * 36 * 3 * 10, "{threads} threads");
	}
	let mut got = Vec::new();
	assert_eq!(render_video(&doc, &View::Plan, 5, 4, 64, 36, 1, &mut got).unwrap_err().code, ErrorCode::InvalidArgument);
	assert_eq!(render_video(&doc, &View::Plan, 0, 4, 15, 36, 1, &mut got).unwrap_err().code, ErrorCode::InvalidArgument);
	assert!(got.is_empty());
}
