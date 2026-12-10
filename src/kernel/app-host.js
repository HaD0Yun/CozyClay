// The page side of the CozyClay app (native/app). In a browser tab there is no app: inApp() is false and nothing
// here is used. Messages: native/app/README.md.

let seq = 0;
const waiting = new Map();

/** Whether this page runs inside the app's window. */
export function inApp() {
	return typeof window !== "undefined" && typeof window.ipc?.postMessage === "function";
}

/** Asks the app for `method` ("<part>.<name>") with `params`. Resolves with the answer; rejects with the refusal. */
export function appCall(method, params) {
	if (!inApp()) return Promise.reject(new Error("not inside the app"));
	const id = ++seq;
	return new Promise((resolve, reject) => {
		waiting.set(id, { resolve, reject });
		window.ipc.postMessage(JSON.stringify({ id, method, params: params ?? null }));
	});
}

if (typeof window !== "undefined") {
	window.__cozyclayAppAnswer = (id, ok, value) => {
		const entry = waiting.get(id);
		if (!entry) return;
		waiting.delete(id);
		if (ok) entry.resolve(value);
		else entry.reject(new Error(typeof value === "string" ? value : JSON.stringify(value)));
	};
}
