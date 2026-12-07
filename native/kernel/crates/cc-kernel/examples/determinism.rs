//! The kernel as a WASM module, for the determinism test (tests/determinism.rs):
//! `cargo build --release -p cc-kernel --example determinism --target wasm32-unknown-unknown`.
//! Exports `det_alloc(len) -> ptr`, `det_handle(ptr, len) -> ptr` (a kernel that measures through the tests'
//! double) and `det_handle_own(ptr, len) -> ptr` (a kernel on its own measurement, as the page and the native
//! binary run it); a response is a little-endian u32 length, then the UTF-8 text, as cc-wasm gives it. No imports.

#[path = "../tests/support/double.rs"]
mod double;

use std::cell::RefCell;

thread_local! {
	static KERNEL: RefCell<cc_kernel::Kernel> = RefCell::new(double::double_kernel());
	static OWN: RefCell<cc_kernel::Kernel> = RefCell::new(cc_kernel::Kernel::new());
	static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[no_mangle]
pub extern "C" fn det_alloc(len: usize) -> *mut u8 {
	let mut buffer = Vec::<u8>::with_capacity(len.max(1));
	let ptr = buffer.as_mut_ptr();
	core::mem::forget(buffer);
	ptr
}

unsafe fn answer(ptr: *mut u8, len: usize, own: bool) -> *const u8 {
	let bytes = Vec::from_raw_parts(ptr, len, len.max(1));
	let request = String::from_utf8_lossy(&bytes).to_string();
	let response = if own { OWN.with(|k| k.borrow_mut().handle(&request)) } else { KERNEL.with(|k| k.borrow_mut().handle(&request)) };
	OUT.with(|out| {
		let mut out = out.borrow_mut();
		out.clear();
		out.extend_from_slice(&(response.len() as u32).to_le_bytes());
		out.extend_from_slice(response.as_bytes());
		out.as_ptr()
	})
}

/// # Safety
/// `ptr` holds `len` bytes of UTF-8 written by the host after `det_alloc(len)`.
#[no_mangle]
pub unsafe extern "C" fn det_handle(ptr: *mut u8, len: usize) -> *const u8 {
	answer(ptr, len, false)
}

/// # Safety
/// `ptr` holds `len` bytes of UTF-8 written by the host after `det_alloc(len)`.
#[no_mangle]
pub unsafe extern "C" fn det_handle_own(ptr: *mut u8, len: usize) -> *const u8 {
	answer(ptr, len, true)
}

#[allow(dead_code)]
fn main() {}
