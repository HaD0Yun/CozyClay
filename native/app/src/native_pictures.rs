//! Pictures and video drawn by the kernel on this machine's GPU, without the page.
//!
//! The page hands over what it would draw itself (src/kernel/app-pictures.js): the project document as the project
//! file writes it, the frames and the view settings, the launch look and its overlay settings. The frames are made by
//! the same Rust as the page's (cc-viewport export.rs and capture.rs make each frame's draw list, cc-gpu draws it), here
//! on this machine's GPU. The system encodes H.264 (native_pictures/encoder.rs).
//!
//! Methods (README.md): `native.info`, `native.still`, `native.video`. The answer is JSON text
//! `{ "ok": true, "value": ... }` or `{ "ok": false, "value": "<why>" }`: the two last arguments of
//! `window.__cozyclayAppAnswer`. A refusal is never the end of an export: the page then draws it the page's way.
//!
//! Every request is drawn on one thread of this part, which owns the GPU device for the app's life (cc-gpu keeps its
//! pipelines per thread, and the page's overlay settings are the thread's).

mod encoder;

use cc_doc::json::{self, Value};
use cc_gpu::frame::{DrawList, FrameSource, GpuError, Output, Pixels, Renderer, Target, VideoSink};
use cc_view::scene::sh_assets::{missing_asset, Snapshot};
use cc_viewport::capture::{still_list, still_of, Pass};
use cc_viewport::picture::{Picture, Refused, View};
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// The word every answer of this part carries as `sign`: only this file writes it.
#[cfg(target_os = "macos")]
pub const SIGN: &str = "app-native-cc-gpu-metal";
#[cfg(not(target_os = "macos"))]
pub const SIGN: &str = "app-native-cc-gpu";

/// One request of the page as JSON text (`{ "method": "native.<name>", "params": ... }`); the answer as JSON text.
/// `None`: not a method of this part. May take long: the shell calls it off the window's thread.
pub fn handle(request: &str, assets: Snapshot) -> Option<String> {
    let method = json::parse(request).ok()?.get("method")?.as_str()?.to_string();
    if !method.starts_with("native.") {
        return None;
    }
    Some(ask(request, false, assets))
}

/// `cozyclay-app --native <request file> [<more request files>]`: each request answered as the page's would be, on
/// standard output, one line each, with no window. A `file` in the params writes the picture or video there instead of
/// answering its bytes (only here: the page names no paths). `None` when the arguments are not this flag's.
pub fn cli(args: &[String]) -> Option<i32> {
    if args.first().map(String::as_str) != Some("--native") {
        return None;
    }
    if args.len() < 2 {
        eprintln!("usage: cozyclay-app --native <request json file>...");
        return Some(2);
    }
    let mut code = 0;
    for path in &args[1..] {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("cannot read {path}: {e}");
                return Some(1);
            }
        };
        let answer = ask(&text, true, Snapshot::default());
        if !answer.starts_with("{\"ok\":true") {
            code = 1;
        }
        println!("{answer}");
    }
    Some(code)
}

type Job = (String, bool, Snapshot, mpsc::Sender<String>);

/// Sends a request to the drawing thread (started at the first request) and waits for its answer.
fn ask(request: &str, files: bool, assets: Snapshot) -> String {
    static WORKER: OnceLock<Mutex<mpsc::Sender<Job>>> = OnceLock::new();
    let sender = WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("native-pictures".into())
            .spawn(move || {
                cc_viewport::list::bind();
                cc_viewport::pose::bind();
                cc_viewport::overlays::bind();
                for (request, files, assets, reply) in rx {
                    let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| assets.with(|| answer(&request, files))))
                        .unwrap_or_else(|_| Err("the native pictures stopped on this request".into()));
                    let _ = reply.send(envelope(answer));
                }
            })
            .expect("the native pictures thread");
        Mutex::new(tx)
    });
    let (tx, rx) = mpsc::channel();
    let sent = sender.lock().map_err(|_| ()).and_then(|s| s.send((request.to_string(), files, assets, tx)).map_err(|_| ()));
    if sent.is_err() {
        return envelope(Err("the native pictures thread is gone".into()));
    }
    rx.recv().unwrap_or_else(|_| envelope(Err("the native pictures thread is gone".into())))
}

fn envelope(answer: Result<Value, String>) -> String {
    match answer {
        Ok(v) => Value::obj(vec![("ok", Value::Bool(true)), ("value", v)]).to_json(),
        Err(why) => Value::obj(vec![("ok", Value::Bool(false)), ("value", Value::str(why))]).to_json(),
    }
}

fn refused(e: Refused) -> String {
    e.message().to_string()
}

fn answer(request: &str, files: bool) -> Result<Value, String> {
    let request = json::parse(request).map_err(|e| format!("the request is not JSON: {}", e.message))?;
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    let params = request.get("params").cloned().unwrap_or(Value::Null);
    if params.get("file").is_some() && !files {
        return Err("the page names no file".into());
    }
    match method {
        "native.info" => info(),
        "native.still" => still(&params, files),
        "native.video" => video(&params, files),
        other => Err(format!("the app has no method {other}")),
    }
}

/// The device, as the first picture opens it.
fn info() -> Result<Value, String> {
    cc_cli::pictures::with_renderer(|r| {
        let i = r.gpu.info();
        Ok(Value::obj(vec![("sign", Value::str(SIGN)), ("backend", Value::str(i.backend)), ("adapter", Value::str(i.name)), ("driver", Value::str(i.driver)), ("encoder", Value::str(VIDEO_ENCODER))]))
    })
    .map_err(|e| e.message)
}

/// What encodes the video here.
#[cfg(target_os = "macos")]
const VIDEO_ENCODER: &str = "the system's H.264 encoder";
#[cfg(windows)]
const VIDEO_ENCODER: &str = "Media Foundation H.264";
#[cfg(not(any(target_os = "macos", windows)))]
const VIDEO_ENCODER: &str = "none";

/// The params every picture shares: the document (JSON text), and the page's launch look and overlay settings, set on
/// this thread as the page sets them on its module (view-shadow.js `view.launch`, export.js `sendOverlays`).
fn document_of(params: &Value, files: bool) -> Result<Value, String> {
    if let Some(launch) = params.get("launch").filter(|v| !v.is_null()) {
        cc_viewport::overlays::launch(launch)?;
    }
    let overlays = params.get("overlays").filter(|v| !v.is_null());
    cc_viewport::export::set_page_overlays(overlays.map(cc_viewport::export::page_overlays_of));
    let text = params.get("document").and_then(Value::as_str).ok_or("no document was handed over")?;
    let doc = json::parse(text).map_err(|e| format!("the document is not JSON: {}", e.message))?;
    if !files {
        if let Some(id) = cc_view::page::kernel_doc::active_scene(&doc).and_then(missing_asset) {
            return Err(format!("the stage has no complete copy of asset {id}"));
        }
    }
    Ok(doc)
}

fn write_file(params: &Value, files: bool, bytes: &[u8]) -> Result<Option<String>, String> {
    match params.get("file").and_then(Value::as_str) {
        Some(path) if files => {
            std::fs::write(path, bytes).map_err(|e| format!("cannot write {path}: {e}"))?;
            Ok(Some(path.to_string()))
        }
        _ => Ok(None),
    }
}

fn ms(t: Instant) -> Value {
    Value::num((t.elapsed().as_secs_f64() * 10_000.0).round() / 10.0)
}

/// `native.still`: one colour still as the page's capture draws it (capture.rs `still_of`: `request` is the page's
/// capture request), PNG. Answers `{ png (base64) | file, width, height, record, renderer, ms }`.
fn still(params: &Value, files: bool) -> Result<Value, String> {
    let t = Instant::now();
    let doc = document_of(params, files)?;
    let request = params.get("request").ok_or("no capture request was handed over")?;
    let still = still_of(&doc, request).map_err(refused)?;
    if still.pass != Pass::Color {
        return Err("the app draws colour stills; data passes are drawn by the page".into());
    }
    let (list, report, lettered, faded) = still_list(&doc, &still).map_err(refused)?;
    let (width, height) = (still.picture.width, still.picture.height);
    let pixels = cc_cli::pictures::with_renderer(|r| r.render(&list, Target { width, height }, Output::Color).map_err(|e| cc_doc::KernelError::new(cc_doc::ErrorCode::Io, e.0))).map_err(|e| e.message)?;
    let png = cc_kernel::encode_png(&cc_kernel::Image { width, height, rgba: pixels.rgba });
    let mut out = vec![
        ("sign", Value::str(SIGN)),
        ("width", Value::num(width as f64)),
        ("height", Value::num(height as f64)),
        ("record", cc_viewport::capture::record(&still, &report, lettered, faded, 4)),
        ("renderer", info()?),
        ("ms", ms(t)),
    ];
    match write_file(params, files, &png)? {
        Some(path) => out.push(("file", Value::str(path))),
        None => out.push(("png", Value::str(cc_kernel::base64::encode(&png)))),
    }
    Ok(Value::obj(out))
}

/// Each frame's draw list, as the page's export draws it (export.rs `export_list`); the first refusal kept.
struct Lists<'a> {
    doc: &'a Value,
    view: View,
    width: u32,
    height: u32,
    toon: bool,
    refusal: Option<String>,
}

impl FrameSource for Lists<'_> {
    fn frame(&mut self, frame: u32) -> Result<DrawList, GpuError> {
        let picture = Picture { frame, view: self.view.clone(), width: self.width, height: self.height, toon: self.toon };
        cc_viewport::export::export_list(self.doc, &picture).map(|(list, _, _)| list).map_err(|e| {
            let why = refused(e);
            self.refusal.get_or_insert(why.clone());
            GpuError(why)
        })
    }
}

/// The frames into the encoder, each one's SHA-256 kept (the page's export answers them as `hashes`).
struct Sink {
    encoder: Option<encoder::Encoder>,
    hashes: Vec<Value>,
    encode_ms: f64,
}

impl VideoSink for Sink {
    fn begin(&mut self, _width: u32, _height: u32, _fps: f32, _frames: u32) -> Result<(), GpuError> {
        Ok(())
    }
    fn frame(&mut self, index: u32, pixels: &Pixels) -> Result<(), GpuError> {
        let t = Instant::now();
        self.hashes.push(Value::str(sha256_hex(&pixels.rgba)));
        let encoder = self.encoder.as_mut().ok_or_else(|| GpuError("the encoder is closed".into()))?;
        encoder.frame(index, &pixels.rgba).map_err(GpuError)?;
        self.encode_ms += t.elapsed().as_secs_f64() * 1000.0;
        Ok(())
    }
    fn end(&mut self) -> Result<(), GpuError> {
        Ok(())
    }
}

/// `native.video`: the page's video export (App.jsx `runKernelShotExport`) drawn here: frames `startFrame..=endFrame`
/// of the document through `view` ("timeline", or "shot" with `shotId`) at `width` x `height` and `fps`, `toon` the
/// Studio's view setting. Answers what the page's `exportOffscreenVideo` answers, with the file as `mp4` (base64) or
/// `file`, and what drew it and how long each part took.
fn video(params: &Value, files: bool) -> Result<Value, String> {
    let t = Instant::now();
    let num = |k: &str| params.get(k).and_then(Value::as_f64).filter(|n| n.is_finite());
    let (start, end, count) = cc_gpu::capture::normalize_frame_range(num("startFrame").unwrap_or(f64::NAN), num("endFrame").unwrap_or(f64::NAN))?;
    let fps = num("fps").filter(|f| *f > 0.0).ok_or("Offscreen export fps must be positive")?;
    let width = num("width").filter(|w| w.fract() == 0.0 && (1.0..=8192.0).contains(w)).ok_or("Offscreen export has invalid dimensions")? as u32;
    let height = num("height").filter(|h| h.fract() == 0.0 && (1.0..=8192.0).contains(h)).ok_or("Offscreen export has invalid dimensions")? as u32;
    let toon = params.get("toon").and_then(Value::as_bool).unwrap_or(true);
    let view = cc_viewport::export::view_named(params.get("view").and_then(Value::as_str).unwrap_or("timeline"), params.get("shotId").and_then(Value::as_str)).map_err(refused)?;
    let doc = document_of(params, files)?;
    // the device before the encoder: a machine without a GPU is refused before anything is encoded
    let device = info()?;
    let mut sink = Sink { encoder: Some(encoder::Encoder::new(width, height, fps)?), hashes: Vec::with_capacity(count as usize), encode_ms: 0.0 };
    let mut lists = Lists { doc: &doc, view, width, height, toon, refusal: None };
    let drawn = cc_cli::pictures::with_renderer(|r| r.render_range(&mut lists, start, end, fps as f32, Target { width, height }, &mut sink).map_err(|e| cc_doc::KernelError::new(cc_doc::ErrorCode::Io, e.0)));
    let report = match (drawn, lists.refusal) {
        (Ok(report), _) => report,
        (Err(_), Some(first)) => return Err(first),
        (Err(e), None) => return Err(e.message),
    };
    let t_finish = Instant::now();
    let encoded = sink.encoder.take().ok_or("the encoder is closed")?.finish()?;
    let encoded_count = encoded.frame_count();
    if encoded_count != count as usize {
        return Err(format!("the encoder wrote {encoded_count} frames, expected {count}"));
    }
    let (mp4, codec) = encoded.mp4(width, height)?;
    let finish_ms = t_finish.elapsed().as_secs_f64() * 1000.0;
    let mut out = vec![
        ("sign", Value::str(SIGN)),
        ("startFrame", Value::num(start as f64)),
        ("endFrame", Value::num(end as f64)),
        ("frameCount", Value::num(count as f64)),
        ("fps", Value::num(fps)),
        ("width", Value::num(width as f64)),
        ("height", Value::num(height as f64)),
        ("codec", Value::str(codec)),
        ("mimeType", Value::str("video/mp4")),
        ("encodedFrameCount", Value::num(encoded_count as f64)),
        ("hashes", Value::Arr(sink.hashes)),
        ("bytes", Value::num(mp4.len() as f64)),
        ("renderer", device),
        ("encoder", Value::str(VIDEO_ENCODER)),
        (
            "ms",
            Value::obj(vec![
                ("draw", Value::num((report.draw_ms * 10.0).round() / 10.0)),
                ("encode", Value::num(((sink.encode_ms + finish_ms) * 10.0).round() / 10.0)),
                ("total", ms(t)),
            ]),
        ),
    ];
    match write_file(params, files, &mp4)? {
        Some(path) => out.push(("file", Value::str(path))),
        None => out.push(("mp4", Value::str(cc_kernel::base64::encode(&mp4)))),
    }
    Ok(Value::obj(out))
}

/// SHA-256 of `bytes` as lower-case hex (the page's `pixelHash`).
fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    use std::fmt::Write;
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        write!(&mut hex, "{byte:02x}").expect("writing to a string");
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;

    fn handle(request: &str) -> Option<String> {
        super::handle(request, Snapshot::default())
    }

    #[test]
    fn only_native_methods_are_this_parts() {
        assert_eq!(handle(r#"{"method":"stage.draw","params":null}"#), None);
        assert_eq!(handle("not json"), None);
        let a = handle(r#"{"method":"native.nothing","params":null}"#).unwrap();
        assert_eq!(a, r#"{"ok":false,"value":"the app has no method native.nothing"}"#);
    }

    #[test]
    fn a_bad_video_request_is_refused_with_the_pages_words() {
        let a = handle(r#"{"method":"native.video","params":{"startFrame":3,"endFrame":1,"fps":24,"width":64,"height":64}}"#).unwrap();
        assert!(a.contains("Offscreen export needs an inclusive non-negative range, got 3..1"), "{a}");
        let a = handle(r#"{"method":"native.video","params":{"startFrame":0,"endFrame":1,"fps":0,"width":64,"height":64}}"#).unwrap();
        assert!(a.contains("fps must be positive"), "{a}");
        // the page names no file
        let a = handle(r#"{"method":"native.still","params":{"document":"{}","request":{},"file":"/tmp/x.png"}}"#).unwrap();
        assert!(a.starts_with(r#"{"ok":false"#), "{a}");
    }

    fn cutout_request() -> String {
        use serde_json::json;
        let scene = json!({
            "id": "s", "stage": { "characters": [] },
            "objects": [{
                "id": "card", "renderer": "cutout", "assetId": "img-1",
                "x": 0, "y": 0, "z": 0, "rot": 0, "height": 2, "footprint": { "width": 2 },
            }],
        });
        let document = json!({ "scenes": { "activeSceneId": "s", "scenes": [scene] } });
        json!({ "method": "native.still", "params": {
            "document": document.to_string(),
            "request": { "width": 128, "height": 128, "camera": { "position": [0, 1, 4], "quaternion": [0, 0, 0, 1], "fov": 45 } }
        }}).to_string()
    }

    #[test]
    fn missing_images_go_back_to_the_page_before_rendering() {
        let reply = handle(&cutout_request()).unwrap();
        assert!(reply.contains("no complete copy of asset img-1"), "{reply}");
    }

    #[test]
    #[ignore = "uses a native graphics device"]
    fn the_export_worker_draws_the_submitted_texture_even_after_an_edit() {
        use cc_view::scene::sh_assets::put_picture;
        Snapshot::default().with(|| {
            let capture = |assets| {
                let reply = super::handle(&cutout_request(), assets).unwrap();
                let value: serde_json::Value = serde_json::from_str(&reply).unwrap();
                assert_eq!(value["ok"], true, "{}", value["value"]);
                value["value"]["png"].as_str().unwrap().to_owned()
            };
            assert!(put_picture("img-1", 1, 1, &[255, 0, 0, 255]));
            let before = capture(Snapshot::capture());
            let pinned = Snapshot::capture();
            assert!(put_picture("img-1", 1, 1, &[0, 0, 255, 255]));
            assert_eq!(capture(pinned), before);
            assert_ne!(capture(Snapshot::capture()), before);
            assert!(handle(&cutout_request()).unwrap().contains("no complete copy of asset img-1"));
        });
    }

    /// The windowless run of `--native`: `NATIVE_REQUESTS="<request file> ..." cargo test --release -- --ignored
    /// --nocapture native_requests` answers each request file as the app's flag does, from this tree's code.
    #[test]
    #[ignore]
    fn native_requests() {
        let files: Vec<String> = std::env::var("NATIVE_REQUESTS").unwrap_or_default().split_whitespace().map(String::from).collect();
        let mut args = vec!["--native".to_string()];
        args.extend(files);
        assert_eq!(cli(&args), Some(0));
    }

    #[test]
    fn sha256_is_the_standard_one() {
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
