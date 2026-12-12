//! `src/kernel/page-adapter.js` (63 lines at 251d40bb), lane screen-page: NOT ported to Rust, by design of this lane.
//!
//! What the scene kernel bridge needs of the Studio page over its document stores (read, apply as one composed store edit, composing, notify, carry).
//! It is page glue: everything it does is over the page's React stores, the browser's storage, timers and the live
//! hub, none of which exists on the Rust side; the kernel it talks to is already Rust (cc-kernel through cc-wasm). The
//! lane extends it in JS instead: `src/kernel/human-kernel.js` starts the same bridge for human projects under the
//! page switch COZYCLAY_KERNEL_VIEW=1 (PORT-screen.md, screen-page). Its pure document functions (kernel-doc.js) are
//! ported in `kernel_doc.rs`.
