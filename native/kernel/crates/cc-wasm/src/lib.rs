//! cc-wasm: the kernel as a WASM module for the Studio page (CONTRACT.md, "WASM module"). UI lane.
//!
//! Built for wasm32-unknown-unknown with plain cargo, no bundler tool and no imports: the page instantiates the
//! file with an empty import object. Three exports, JSON strings in and out:
//!
//!   cc_alloc(len) -> ptr          room for a request of `len` bytes in the module's memory
//!   cc_free(ptr, len)             give that room back
//!   cc_handle(ptr, len) -> ptr    answer the UTF-8 request at ptr (cc_kernel::Kernel::handle); the result points
//!                                 at 4 bytes (the response length, little-endian) followed by the UTF-8 response.
//!                                 It stays valid until the next cc_handle call; the page copies it out.
//!
//! One kernel per module instance; the page is single-threaded.

use std::cell::RefCell;

use cc_kernel::Kernel;

thread_local! {
	static KERNEL: RefCell<Kernel> = RefCell::new(Kernel::new());
	static RESPONSE: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Answer a request and keep the framed response (length + bytes) until the next call.
pub fn handle(request: &str) -> *const u8 {
	let response = KERNEL.with(|kernel| kernel.borrow_mut().handle(request));
	RESPONSE.with(|slot| {
		let mut framed = slot.borrow_mut();
		framed.clear();
		framed.extend_from_slice(&(response.len() as u32).to_le_bytes());
		framed.extend_from_slice(response.as_bytes());
		framed.as_ptr()
	})
}

#[no_mangle]
pub extern "C" fn cc_alloc(len: usize) -> *mut u8 {
	let mut buffer = Vec::<u8>::with_capacity(len.max(1));
	let ptr = buffer.as_mut_ptr();
	core::mem::forget(buffer);
	ptr
}

/// # Safety
/// `ptr` and `len` are a pair `cc_alloc(len)` returned, not freed before.
#[no_mangle]
pub unsafe extern "C" fn cc_free(ptr: *mut u8, len: usize) {
	if !ptr.is_null() {
		drop(Vec::from_raw_parts(ptr, 0, len.max(1)));
	}
}

/// # Safety
/// `ptr` points at `len` readable bytes (a request the page wrote into room from `cc_alloc`).
#[no_mangle]
pub unsafe extern "C" fn cc_handle(ptr: *const u8, len: usize) -> *const u8 {
	let bytes = if ptr.is_null() { &[][..] } else { core::slice::from_raw_parts(ptr, len) };
	handle(&String::from_utf8_lossy(bytes))
}

#[cfg(test)]
mod tests {
	use super::*;

	fn call(request: &str) -> String {
		let ptr = cc_alloc(request.len());
		unsafe {
			core::ptr::copy_nonoverlapping(request.as_ptr(), ptr, request.len());
			let out = cc_handle(ptr, request.len());
			cc_free(ptr, request.len());
			let len = u32::from_le_bytes([*out, *out.add(1), *out.add(2), *out.add(3)]) as usize;
			String::from_utf8(core::slice::from_raw_parts(out.add(4), len).to_vec()).unwrap()
		}
	}

	#[test]
	fn the_c_surface_answers_like_the_kernel() {
		assert_eq!(call(r#"{"id":1,"method":"version"}"#), r#"{"id":1,"ok":true,"result":{"kernel":"0.1.0","contract":1}}"#);
		let opened = call(r#"{"id":2,"method":"new","session":"page","params":{"form":"box"}}"#);
		assert!(opened.starts_with(r#"{"id":2,"ok":true,"result":{"revision":1,"branch":"main","form":"box","#), "{opened}");
		// an eval answers what the kernel itself answers to the same requests, whatever is built behind it
		let eval = r#"{"id":3,"method":"eval","session":"page","params":{"script":"a = box(1, 1, 1)"}}"#;
		let mut kernel = cc_kernel::Kernel::new();
		kernel.handle(r#"{"id":2,"method":"new","session":"page","params":{"form":"box"}}"#);
		assert_eq!(call(eval), kernel.handle(eval));
		assert!(call("not json").contains(r#""code":"INVALID_DOCUMENT""#));
	}
}
