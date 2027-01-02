// What an agent is told over MCP. It pays for every word it reads and for every one it has to copy back, so a revision
// is eight characters, and a saved change answers with the picture and with what the agent cannot know: it wrote the
// objects and cuts itself, so only the ones the user changed by hand are named.
const SHORT = 8;
const short = value => typeof value === "string" && /^[a-f0-9]{64}$/.test(value) ? value.slice(0, SHORT) : value;
const USUAL = new Set(["revision", "active", "title", "sceneId", "scenes", "frame", "frames", "fps", "selected", "shotAspect", "connected", "serving", "receipt",
	"url", "gridView", "objects", "cuts", "characters", "sheet"]);
const LAYOUT = new Set(["frame", "frames", "columns", "stepX", "stepY", "tileWidth", "tileHeight", "width", "height", "connected", "serving", "url"]);
const round = value => Array.isArray(value) ? value.map(round) : typeof value === "number" ? Math.round(value * 1000) / 1000 : value;

const byUser = rows => rows.filter(row => row.byHand || row.poseKeys || row.posedMotion || row.bodies?.some(body => body.poseKeys || body.posedMotion))
	.map(({ joints: _joints, bodies: _bodies, ...row }) => Object.fromEntries(Object.entries(row).map(([key, value]) => [key, round(value)])));

function changeBrief({ revision, preview = {}, changed, leftOut, noEffect }, told) {
	const answer = { revision: short(revision), ...(changed === false ? { unchanged: true } : {}), ...(leftOut ? { leftOut } : {}), ...(noEffect ? { noEffect } : {}) };
	for (const [key, value] of Object.entries(preview)) if (!USUAL.has(key)) answer[key] = value;
	if (preview.connected === false) Object.assign(answer, { connected: false, url: preview.url });
	// What the user did by hand is told once, and again when it is different.
	for (const key of ["objects", "cuts", "characters"]) {
		const rows = key === "characters" ? preview[key] ?? [] : byUser(preview[key] ?? []), seen = JSON.stringify(rows);
		if (rows.length && told[key] !== seen) answer[key] = rows;
		told[key] = seen;
	}
	if (preview.sheet?.measurements) answer.measurements = preview.sheet.measurements;
	return answer;
}

function pictureBrief(result) {
	return Object.fromEntries(Object.entries(result).filter(([key]) => !LAYOUT.has(key)).map(([key, value]) => [key, key === "revision" ? short(value) : value]));
}

export function brief(name, result, told) {
	if (name === "scene_edit" || name === "scene_write") return changeBrief(result, told);
	if (name === "scene_capture") return pictureBrief(result);
	return result.revision ? { ...result, revision: short(result.revision) } : result;
}
