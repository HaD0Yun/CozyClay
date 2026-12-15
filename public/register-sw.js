// A waiting worker takes over after the last editing tab closes.
if ("serviceWorker" in navigator) {
	window.addEventListener("load", () => {
		navigator.serviceWorker.register("/sw.js", { scope: "/" }).catch(() => {});
	}, { once: true });
}
