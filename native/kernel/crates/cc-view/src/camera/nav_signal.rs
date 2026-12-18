//! Port of `src/nav-signal.js` (7 lines): one coarse navigation signal per gesture start, for onboarding surfaces
//! (the first-open tour, studio-tour.jsx, finishes its Look, Walk, Dolly and Orbit steps on it). FlyControls
//! (controls.rs) announces; nothing else should.
//!
//! The JS dispatched a `cozyclay:nav` window event at once. The session has no window: a signal waits here until the
//! page's `view.event` call takes it (input.rs answers `nav`), and the page dispatches the same event for each one
//! (src/kernel/view-shadow.js), in the order announced.

use std::cell::RefCell;

/// One announcement: `kind` "fly" | "walk" | "dolly" | "orbit" | "pan"; `key` the walk key just pressed (w a s d q e).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavSignal {
	pub kind: String,
	pub key: Option<String>,
}

thread_local! {
	static SIGNALS: RefCell<Vec<NavSignal>> = const { RefCell::new(Vec::new()) };
}

/// `announceNav(kind, key = null)`.
pub fn announce_nav(kind: &str, key: Option<&str>) {
	SIGNALS.with(|s| s.borrow_mut().push(NavSignal { kind: kind.to_string(), key: key.map(str::to_string) }));
}

/// The signals announced since the last call, oldest first.
pub fn take_signals() -> Vec<NavSignal> {
	SIGNALS.with(|s| std::mem::take(&mut *s.borrow_mut()))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn signals_are_taken_once_in_order() {
		take_signals();
		announce_nav("fly", None);
		announce_nav("walk", Some("w"));
		let got = take_signals();
		assert_eq!(got, vec![NavSignal { kind: "fly".into(), key: None }, NavSignal { kind: "walk".into(), key: Some("w".into()) }]);
		assert!(take_signals().is_empty());
	}
}
