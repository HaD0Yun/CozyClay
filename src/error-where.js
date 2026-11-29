// app:error `where` (#1427): which studio area an uncaught error came from, as
// one closed label. error_file/line/col point into a hashed, minified chunk and
// can only be read against that exact release, so rows from different builds
// never group. `where` is the area of the first stack frame that is our own
// source, skipping third-party frames (three, React) inside the same bundle.
//
// Unbundled (vite dev), a frame URL is the source path itself. In a build, the
// chunk is looked up in error-areas.json, which error-where-plugin.js writes
// next to the chunks from hidden source maps: per chunk line, the columns where
// the area changes. Only area indices are in it, never a source path, and the
// maps themselves are not shipped. Only the label leaves the browser.

export const WHERE_VALUES = Object.freeze(["viewport", "motion", "agent", "timeline", "inspector", "export", "io", "ui", "app", "core", "vendor", "other", "unmapped"]);
// Frames passed over to find the caller: third-party code, and the studio's
// command bus and document stores ("core"), whose throwers only relay a refusal
// for whichever panel or tool asked. A stack of nothing else reports them.
const PASS_THROUGH = new Set(["vendor", "core"]);

// First match wins. Paths are relative to the repo ("src/motion3/x.js", "node_modules/three/...").
const AREA_RULES = [
	["vendor", /(?:^|\/)node_modules\/|^\0|^vite\/|^\/@/],
	["other", /^src\/(?:[^/]*telemetry[^/]*|analytics[^/]*|[^/]*-friction\.js|crash-telemetry\.js|error-where[^/]*|dom-mutation-guard\.js|error-boundary\.jsx|line2-raycast-guard\.js)$/],
	["core", /^src\/(?:domains\/|commands\/|command-|store\/|document-|studio-actions|history|semantic-edit)/],
	["agent", /^src\/(?:agent-|studio-|host-agent|bus-task|post-turn|fix-send|context-chip|motion3\/agent|shell\/[^/]*[Aa]gent)/],
	["export", /^src\/(?:export-|offscreen-export|mp4-muxer|otio|usd-camera|ai-reference-|stage-capture|depth-plate|receipt-|render-passes|review-burn-in|keyframe-pack)/],
	["motion", /^src\/(?:motion3?\/|motion-v4\/|motion-|poser\/|pose|posestudio|ik-|character-playback|held-object|finger-handles|range-pin|draft-ghost|fix-original-ghost|physics-|sample-motions|speed-envelope|object-travel|object-path|object-grasp)/],
	["timeline", /^src\/(?:timeline-|cuts|shot|storyboard|review-|note-range|use-shot-camera-tracks|use-rail-recording|camera-rail|camera-performance|rail-|playback-|sample-at)/],
	["inspector", /^src\/(?:panels\/|hierarchy-|shell\/(?:DetailsSlot|Inspector|Details)|settings-menu|object-catalog|range-pin-panel|wheel-number|ui-scrub)/],
	["io", /^src\/(?:project|zip-store|scenes\.js|scene-assets|scene-asset-cache|scene-fbx|asset-|mesh-sniff|character-import|host-project-files|kits\/|install|pwa|update\/|playground|guest-start|starter-scenes|retired-kinds)/],
	["viewport", /^src\/(?:stage-|scene-|dualview|planview|controls|camera-|viewport-|object-|gizmo|grid-|sculpt-|shared-sculpt|use-sculpt|lowvis\/|effects\/|room|props|proxy-figure|imported-|character-|rig-|material-|primitive-|soft-shadows|light-|matte|view-|ik-camera|floor-|annotate|crane-|editor-view|fly-speed|dolly|coplanar|solid-|world-scale|ghost-|blurmove|capture-fade|auto-|part-colours|plan-|text\/|use-render-activity|use-webgl)/],
	["ui", /^src\/(?:shell\/|ui\.jsx|popover|locale|theme|camera-tutorial|first-success|first-launch|use-case|use-first-success|friction-hint|source-offer|result-modal|resource-status|content-tile|workflow\/|workflow-entry|site\/|styles\/)/],
	["app", /^src\/(?:App\.jsx|main\.jsx|app-)/],
];

/** The area label for one source module path. */
export function areaForSource(path) {
	const clean = String(path ?? "").replace(/^(?:\.\.\/)+|^\.\//, "").replace(/[?#].*$/, "");
	for (const [area, pattern] of AREA_RULES) if (pattern.test(clean)) return area;
	return "other";
}

// Same-origin script frames only (analytics.js describeError decides what is "app").
const FRAME = /(https?:\/\/[^\s()]+?):(\d+):(\d+)/g;
const TABLE_TIMEOUT_MS = 3000;
const loading = new Map();
const loaded = new Map();

function loadTable(url, fetcher) {
	if (!loading.has(url)) {
		const timeout = new Promise((resolve) => setTimeout(() => resolve(null), TABLE_TIMEOUT_MS));
		const load = Promise.resolve().then(() => fetcher(url)).then((response) => (response?.ok ? response.json() : null)).catch(() => null);
		loading.set(url, Promise.race([load, timeout]).then((table) => { loaded.set(url, table); return table; }));
	}
	return loading.get(url);
}

/** The area at a 1-based line/column of one chunk, from its table entry; null when it has none. */
export function areaAt(entry, line, col) {
	const lines = entry?.lines;
	if (!Array.isArray(lines) || !(line >= 1)) return null;
	for (let row = Math.min(line, lines.length) - 1; row >= 0; row -= 1) {
		const runs = lines[row];
		if (!Array.isArray(runs) || runs.length === 0) continue;
		let found = null;
		for (let i = 0; i < runs.length; i += 2) {
			if (row === line - 1 && runs[i] > col - 1) break;
			found = runs[i + 1];
		}
		if (found !== null) return WHERE_VALUES[found] ?? null;
		// The error is left of the first mapped column on its line: the previous line's last area runs into it.
	}
	return null;
}

function ownFrames(error, origin) {
	let stack;
	try {
		stack = typeof error?.stack === "string" ? error.stack.slice(0, 4000) : "";
	} catch {
		stack = "";
	}
	const frames = [];
	for (const match of stack.matchAll(FRAME)) {
		try {
			const url = new URL(match[1]);
			if (origin && url.origin === origin) frames.push({ url, line: Number(match[2]), col: Number(match[3]) });
		} catch {
			// Not a URL: not one of our frames.
		}
	}
	return frames;
}

// { where } from the frames, or { table } naming the area table still to load.
function scan(frames) {
	let unmapped = false, passed = null;
	for (const { url, line, col } of frames) {
		const path = decodeURIComponent(url.pathname);
		let area;
		if (/\/assets\/[^/]+\.js$/.test(path)) {
			const tableUrl = new URL("error-areas.json", url).href;
			if (!loaded.has(tableUrl)) return { table: tableUrl };
			const entry = loaded.get(tableUrl)?.files?.[path.slice(path.lastIndexOf("/") + 1)];
			area = entry ? areaAt(entry, line, col) : null;
			if (!area) { unmapped = true; continue; }
		} else {
			area = areaForSource(path.replace(/^\/(?:@fs\/.*?\/)?/, "").replace(/^.*?\/(node_modules\/)/, "$1"));
		}
		if (!PASS_THROUGH.has(area)) return { where: area };
		if (passed !== "core") passed = area;
	}
	return { where: passed === "core" ? "core" : unmapped ? "unmapped" : "vendor" };
}

/**
 * Hands send({ where }) (or send({}) when no frame is our own script) for one
 * thrown value: at once when the answer needs no table or the table is already
 * here, else once it has loaded (or failed, as "unmapped"). Stack text, frames
 * of another origin and extensions never leave this function.
 */
export function withErrorWhere(error, send, origin = globalThis.location?.origin ?? "", fetcher = (url) => globalThis.fetch?.(url, { cache: "force-cache" })) {
	let frames = [];
	try {
		frames = ownFrames(error, origin);
	} catch {
		frames = [];
	}
	if (frames.length === 0) return send({});
	const step = () => {
		let result;
		try {
			result = scan(frames);
		} catch {
			return send({});
		}
		if (!result.table) return send({ where: result.where });
		return loadTable(result.table, fetcher).then(step);
	};
	return step();
}
