// The studio's crash net: root boundary exists and layout writes are guarded.
import { readFileSync } from "node:fs";
const main = readFileSync(new URL("../src/scene-node/main.jsx", import.meta.url), "utf8");
const boundary = readFileSync(new URL("../src/error-boundary.jsx", import.meta.url), "utf8");
const workspace = readFileSync(new URL("../src/shell/use-workspace.js", import.meta.url), "utf8");
let failures = 0;
const ok = (name, pass) => { console.log(`${pass ? "PASS" : "FAIL"} ${name}`); if (!pass) failures += 1; };
ok("main mounts the scene editor inside the boundary", main.includes('ErrorBoundary') && main.includes('<ErrorBoundary>') && main.includes('<SceneEditor '));
ok("boundary implements getDerivedStateFromError and componentDidCatch", boundary.includes('getDerivedStateFromError') && boundary.includes('componentDidCatch'));
ok("boundary offers a named reload recovery", boundary.includes('window.location.reload') && boundary.includes('ko('));
ok("workspace layout write is try/catch guarded", /localStorage\.setItem\(WORKSPACE_LAYOUT_KEY[\s\S]{0,400}?\}\s*catch/.test(workspace.replace(/\s+/g,' ')) || workspace.includes('localStorage.setItem(WORKSPACE_LAYOUT_KEY') && workspace.includes('workspace layout not saved'));
// componentDidCatch reports app:render_crash once per crash with a closed type label only.
// The boundary is JSX, so vite loads it; the seam comes from the same module graph.
const { createServer } = await import("vite");
const server = await createServer({ configFile: false, logLevel: "silent", server: { middlewareMode: true, hmr: false },
	optimizeDeps: { noDiscovery: true, include: [] }, appType: "custom" });
try {
	const { default: ErrorBoundary } = await server.ssrLoadModule("/src/error-boundary.jsx");
	const { crashTelemetrySeam } = await server.ssrLoadModule("/src/crash-telemetry.js");
	const sent = [];
	const restore = crashTelemetrySeam((event, props) => sent.push({ event, props }));
	const quiet = console.error;
	console.error = () => {};
	try {
		const crash = new TypeError("private /Users/me/scene.cclayproject");
		new ErrorBoundary({ children: null }).componentDidCatch(crash, { componentStack: "\n    at PrivateName" });
	} finally {
		console.error = quiet;
		restore();
	}
	ok("componentDidCatch emits app:render_crash once with a closed error_type and the UI locale", JSON.stringify(sent) === JSON.stringify([{ event: "app:render_crash", props: { error_type: "TypeError", locale: "en" } }]));
} finally {
	await server.close();
}
console.log(failures === 0 ? "all error-boundary checks PASS" : `${failures} FAILURES`);
process.exit(failures === 0 ? 0 : 1);
