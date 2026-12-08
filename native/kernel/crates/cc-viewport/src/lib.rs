//! The Studio viewport drawn by the kernel (the last lane "page" of PORT-FULL.md): cc-view's session and draw list,
//! sculpt meshes from cc-shape and looks from cc-gpu bound into one draw list (list.rs), drawn by cc-gpu (paint.rs),
//! in the page through WebGPU (web.rs, the module under src/kernel/viewport/) and natively through Metal or Vulkan
//! (examples/viewport-picture.rs, the same code path). See PORT-page.md.
pub mod list;
pub mod paint;
#[cfg(target_arch = "wasm32")]
pub mod web;

pub use paint::SIGN;
