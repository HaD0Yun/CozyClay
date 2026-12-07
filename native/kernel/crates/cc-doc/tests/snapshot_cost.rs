//! What a snapshot costs on a document with 1,000 objects: time, and bytes the history keeps for it (counted by
//! the allocator), against a whole copy of the document. Prints the numbers; asserts only that a snapshot after a
//! one-record change keeps far less than a whole copy (the copy-on-write claim), not a speed.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::Instant;

use cc_doc::json::Value;
use cc_doc::model::{Document, Form};
use cc_doc::snapshot::Snap;
use cc_doc::store::Store;

struct Counting;
static LIVE: AtomicIsize = AtomicIsize::new(0);

unsafe impl GlobalAlloc for Counting {
	unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
		LIVE.fetch_add(layout.size() as isize, Ordering::SeqCst);
		System.alloc(layout)
	}
	unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
		LIVE.fetch_sub(layout.size() as isize, Ordering::SeqCst);
		System.dealloc(ptr, layout)
	}
}

#[global_allocator]
static ALLOC: Counting = Counting;

fn live() -> isize {
	LIVE.load(Ordering::SeqCst)
}

/// An object record as a scene script writes one (two boxes).
fn object(k: usize) -> Value {
	let part = |id: &str, y: f64| {
		Value::obj(vec![
			("id", Value::str(id)),
			("shape", Value::str("box")),
			("size", Value::Arr(vec![Value::num(0.45), Value::num(0.45), Value::num(0.45)])),
			("position", Value::Arr(vec![Value::num(0.0), Value::num(y), Value::num(0.003)])),
			("rotation", Value::Arr(vec![Value::num(0.0), Value::num(0.0), Value::num(0.0)])),
			("color", Value::str("#c2c6c8")),
			("roundness", Value::num(0.1)),
		])
	};
	Value::obj(vec![
		("id", Value::str(format!("sculpt-k{k}"))),
		("name", Value::str(format!("thing{k}"))),
		("renderer", Value::str("sculpt")),
		("x", Value::num(k as f64 * 0.1)),
		("y", Value::num(0.0)),
		("z", Value::num(1.0)),
		("rot", Value::num(0.0)),
		("recipe", Value::obj(vec![("version", Value::num(1.0)), ("parts", Value::Arr(vec![part("b1", 0.225), part("b2", 0.7)]))])),
		("footprint", Value::obj(vec![("width", Value::num(0.45)), ("depth", Value::num(0.456))])),
		("height", Value::num(0.95)),
	])
}

#[test]
fn a_snapshot_of_a_thousand_objects_shares_what_did_not_change() {
	let mut doc = Document::new_project(Form::Box);
	{
		let objects = doc.scene_mut().unwrap().get_mut("objects").unwrap().as_arr_mut().unwrap();
		for k in 1..=1000 {
			objects.push(object(k));
		}
	}
	let json_bytes = doc.to_json().len();
	let first = Snap::of(&doc, None);

	// a whole copy, for comparison
	let before = live();
	let t = Instant::now();
	let copy = doc.clone();
	let copy_time = t.elapsed();
	let copy_bytes = live() - before;
	drop(copy);

	// one record changes; the snapshot after it
	let mut next = doc.clone();
	next.scene_mut().unwrap().get_mut("objects").unwrap().as_arr_mut().unwrap()[500].set("x", Value::num(99.0));
	let before = live();
	let t = Instant::now();
	let snap = Snap::of(&next, Some(&first));
	let snap_time = t.elapsed();
	let kept_bytes = live() - before;
	let unshared = snap.unshared_bytes(&first);

	// the store: 100 one-record transactions, the history they keep
	let mut store = Store::new(doc.clone());
	let before = live();
	let t = Instant::now();
	for k in 0..100 {
		store.transact("patch", |d| { d.scene_mut().unwrap().get_mut("objects").unwrap().as_arr_mut().unwrap()[k].set("x", Value::num(-1.0)); Ok(()) }).unwrap();
	}
	let store_time = t.elapsed() / 100;
	let store_bytes = (live() - before) / 100;

	println!("snapshot cost, 1000 objects, document {json_bytes} bytes of JSON:");
	println!("  whole copy of the document: {copy_bytes} bytes, {copy_time:?}");
	println!("  snapshot after a one-record change: {kept_bytes} bytes kept ({unshared} bytes of JSON not shared with the one before), {snap_time:?}");
	println!("  store transaction (copy, edit, snapshot, history): {store_time:?} each; history grows {store_bytes} bytes per transaction");
	assert!(kept_bytes * 10 < copy_bytes, "a snapshot after one change keeps less than a tenth of a whole copy");
	assert!(store_bytes * 10 < copy_bytes);
}
