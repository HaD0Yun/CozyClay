// The page side of the CozyClay app (native/app). In a browser tab there is no app: inApp() is false and nothing
// here is used. Messages: native/app/README.md.

let seq = 0;
const waiting = new Map();

/** Whether this page runs inside the app's window. */
export function inApp() {
	return typeof window !== "undefined" && typeof window.ipc?.postMessage === "function";
}

/** Asks the app for `method` ("<part>.<name>") with `params`. Resolves with the answer; rejects with the refusal. */
export function appCall(method, params, timeout = 0) {
	if (!inApp()) return Promise.reject(new Error("not inside the app"));
	const id = ++seq;
	return new Promise((resolve, reject) => {
		const message = JSON.stringify({ id, method, params: params ?? null });
		const timer = timeout ? setTimeout(() => {
			waiting.delete(id);
			reject(new Error(`${method} timed out`));
		}, timeout) : null;
		waiting.set(id, { resolve, reject, timer });
		try {
			window.ipc.postMessage(message);
		} catch (error) {
			waiting.delete(id);
			clearTimeout(timer);
			reject(error);
		}
	});
}

if (typeof window !== "undefined") {
	window.__cozyclayAppAnswer = (id, ok, value) => {
		const entry = waiting.get(id);
		if (!entry) return;
		waiting.delete(id);
		clearTimeout(entry.timer);
		if (ok) entry.resolve(value);
		else entry.reject(new Error(typeof value === "string" ? value : JSON.stringify(value)));
	};
}
