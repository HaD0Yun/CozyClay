//! Lane screen-page (PORT-screen.md): the Studio viewport as one Rust session (the DOM's listener order over the
//! three other lanes), case replay for the oracle, the JSON surface the page calls through WASM, every project kind
//! on the kernel in the page (the kernel/*.js bridge extended to human projects), and the page switch that draws the
//! viewport canvas with cc-gpu.
#![allow(dead_code, unused_imports, unused_variables)]

pub mod box_kernel;
pub mod document_mirrors;
pub mod draft_ghost;
pub mod draft_ghost_draw;
pub mod ghost_set;
pub mod kernel_doc;
pub mod kernel_link;
pub mod overlays;
pub mod page_adapter;
pub mod physics_overlay;
pub mod physics_overlay_draw;
pub mod replay;
pub mod scene_kernel;
pub mod session;
pub mod surface;
pub mod view_ghosts;
pub mod view_ghosts_draw;
pub mod check;
// PORT-BIND.md: the page's event entry points and their slots
pub mod entry;
pub mod slots;
pub mod parity;
// lane tr-assets: the tour's marks over the viewport and verify_result's trace plot
pub mod tour_screen;
pub mod trace_plot;
