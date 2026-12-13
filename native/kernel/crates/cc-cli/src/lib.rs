//! What the cozykernel binary adds to the kernel: the Studio's pictures drawn on the machine's GPU (pictures.rs),
//! installed into the kernel the binary serves (`cc_kernel::set_pictures`). A library so the binary's tests install
//! the same pictures.
#[cfg(feature = "studio")]
pub mod pictures;
mod server;
pub use server::serve;
