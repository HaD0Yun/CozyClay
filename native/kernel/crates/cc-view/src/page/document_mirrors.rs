//! `src/document-mirrors.js` (54 lines at 251d40bb), lane screen-page: NOT ported to Rust, by design of this lane.
//!
//! Ref-shaped mirrors of the shot document and the stage envelope over the page's React stores, read when a save or a command uses them.
//! It is page glue: everything it does is over the page's React stores, the browser's storage, timers and the live
//! hub, none of which exists on the Rust side; the kernel it talks to is already Rust (cc-kernel through cc-wasm). The
//! lane extends it in JS instead: `src/kernel/human-kernel.js` starts the same bridge for human projects under the
//! page switch COZYCLAY_KERNEL_VIEW=1 (PORT-screen.md, screen-page). Its pure document functions (kernel-doc.js) are
//! ported in `kernel_doc.rs`.
//!
//! Lane bind-panels: what the mirrors put in the document the viewport session reads (the stage's kernel block, the
//! shot document's waypoints) reaches the session with every commit (`slots/commits.rs`, the carried fields).
