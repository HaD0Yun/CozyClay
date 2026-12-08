//! The page's final picture, video and thumbnails drawn by the kernel's renderer (PORT-BIND.md). Owner: lane
//! bind-export.
//!
//! To bind: offscreen-export.js's frame range (`cc_gpu::capture`), each frame's list from `picture.rs`, drawn by the
//! pass graph on the page's WebGPU device and handed to the page's encoder in order; stills and the data passes
//! (render-passes.js, depth-plate.js); the sculpt, made-object and project thumbnails. The page's entry points
//! (wasm-bindgen functions) of this lane live in this file. Nothing here until bound.
