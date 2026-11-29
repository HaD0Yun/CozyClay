#!/usr/bin/env node
// Browser check in the Studio: a hand the clip holds with is drawn closed, on exactly the frames the clip's `holds` say,
// by what the renderer draws (each look hand part tagged userData.hand, recorded as it is rendered), and the installed
// take's arm and hand joints are the clip's. A clip built here: one figure takes a mug in its right hand and lets it go,
// another lifts a panel in both hands. Checked on every frame scrubbed, at normal speed (the frames the playback renders,
// each matched to the clip frame whose pose it draws), under a timing edit (twice the speed), after it is reset, in the
// shot capture and in an exported video.
//
// Run: `COZYCLAY_LIVE_PORT=<hub> node tools/dev-full.mjs --host 127.0.0.1 --port <port>` in one shell, then
// `QA_URL=http://127.0.0.1:<port>/app/ CDP_PORT=<cdp> COZYCLAY_LIVE_PORT=<hub> node tools/qa-browser.mjs -- node test/lowvis/qa-hand-closed-browser.mjs`
import assert from "node:assert/strict";
import { buildClip } from "../../src/lowvis/engine-simple/engine.js";
import { serializeClip } from "../../src/lowvis/clip.js";
import { JOINTS } from "../../src/lowvis/rig17.js";

const cdpPort = Number(process.env.CDP_PORT || 9341);
const targets = await (await fetch(`http://127.0.0.1:${cdpPort}/json`)).json();
const page = targets.find(t => t.type === "page" && t.url.includes("/app/")) ?? targets.find(t => t.type === "page");
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((resolve, reject) => { ws.onopen = resolve; ws.onerror = reject; });
let seq = 0;
const pending = new Map(), pageErrors = [];
ws.onmessage = event => { const m = JSON.parse(event.data); if (m.method === "Runtime.exceptionThrown") pageErrors.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text); const p = m.id && pending.get(m.id); if (!p) return; pending.delete(m.id); p(m); };
const send = (method, params = {}) => new Promise(resolve => { const id = ++seq; pending.set(id, resolve); ws.send(JSON.stringify({ id, method, params })); });
const evaluate = async expression => {
	const r = (await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true })).result;
	if (r?.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
	return r?.result?.value;
};
const waitFor = async (label, expression, ms = 60000) => { for (const t0 = Date.now(); Date.now() - t0 < ms;) { if (await evaluate(`Boolean(${expression})`).catch(() => false)) return; await new Promise(r => setTimeout(r, 250)); } throw new Error(`timed out: ${label}`); };
const act = (id, args) => evaluate(`(async () => { const r = await window.__cozyclay.runStudioAction(${JSON.stringify(id)}, ${JSON.stringify(args)}); if (r?.ok !== true) throw new Error(${JSON.stringify(id)} + ": " + (r?.code ?? "") + " " + (r?.message ?? "refused")); return r; })()`);
await send("Runtime.enable");
await evaluate("location.reload()");
await new Promise(r => setTimeout(r, 1500));
await waitFor("the Studio QA hook", "window.__cozyclay?.runStudioAction");

// the body the page's look draws a character of scale 1 as (figure.js lookBody): the clip is made for it, as motion.compile makes it
const BODY = await evaluate(`import("/src/lowvis/studio/figure.js").then(m => m.lookBody())`), sized = BODY === 1 ? {} : { scale: BODY };
const F = 96, WHO = ["a", "b"], ARM = ["LeftArm", "LeftForeArm", "LeftHand", "RightArm", "RightForeArm", "RightHand"];
const scene = { frames: F, characters: [{ id: "a", at: [-0.5, 0.15], heading: 0, ...sized }, { id: "b", at: [0.7, 0.1], heading: 0, ...sized }],
	props: [{ id: "table", size: [0.8, 0.75, 0.5], at: [-0.5, 0.375, 0.75] }, { id: "mug", size: [0.08, 0.1, 0.08], at: [-0.65, 0.8, 0.6], moves: true }, { id: "panel", size: [0.6, 0.8, 0.03], at: [0.7, 0.4, 0.55], moves: true }] };
const spec = { demo: "qa-hand", a: [[0, "idle"], [10, "hold", { prop: "mug", hand: "R", at: [0, 0, -0.07], over: 14 }], [30, "pose", { R: [-0.2, 0.3, 0.3], over: 16 }], [60, "pose", { R: [-0.25, 0.1, 0.45], over: 10 }], [72, "release", { prop: "mug" }], [74, "pose", { R: "rest", over: 12 }]],
	b: [[0, "idle"], [6, "hold", { prop: "panel", hand: "both", at: { L: [0.32, 0.2, 0], R: [-0.32, 0.2, 0] }, over: 14 }], [24, "pose", { hands: [0.33, 0.55, 0.45], over: 16 }]] };
const clip = JSON.parse(serializeClip(buildClip(structuredClone(spec), scene).clip));
const holdsOf = (who, f) => clip.characters.find(c => c.id === who).holds?.[f] ?? 0;
const Q = (who, f, joint) => { const c = clip.characters.find(x => x.id === who), j = JOINTS.indexOf(joint); return c.quat.slice((f * 17 + j) * 4, (f * 17 + j) * 4 + 4); };
const P = (who, f, joint) => { const c = clip.characters.find(x => x.id === who), j = JOINTS.indexOf(joint); return c.pos.slice((f * 17 + j) * 3, (f * 17 + j) * 3 + 3); };
const angle = (a, b) => 2 * Math.acos(Math.min(1, Math.abs(a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]))) * 180 / Math.PI;

try {
	const old = await evaluate("window.__cozyclay.objects.map(o => o.id)");
	if (old.length) await act("object.remove", { ids: old });
	for (const id of await evaluate("window.__cozyclay.characters.filter(c => /^lowvis-/.test(c.id)).map(c => c.id)")) await act("character.remove", { characterId: id });
	const out = await evaluate(`(async () => {
		const { installClip } = await import("/src/lowvis/studio/install.js");
		const run = async (id, args) => { const r = await window.__cozyclay.runStudioAction(id, args); return r?.ok === true ? r : null; };
		return installClip(${JSON.stringify(clip)}, run, { existing: {}, turn: true, label: "qa hand", body: ${BODY} });
	})()`);
	assert.equal(out.ok, true, "the clip installs");
	await waitFor("the rigs", `${JSON.stringify(WHO)}.every(w => window.__cozyclay.rigs?.['lowvis-' + w]?.parent) && window.__cozyclay.frameCount >= ${F}`);
	await evaluate("window.__cozyclay.pause()");
	// the recorder: every render of a look's hand part, with the pose its rig holds at that render
	const parts = await evaluate(`(async () => {
		const { SOURCE_REST_QUAT, JOINTS } = await import("/src/lowvis/rig17.js");
		const qa = window.__cozyclay; let root = qa.rigs["lowvis-a"]; while (root.parent) root = root.parent;
		const THREE = { Vector3: root.position.constructor, Quaternion: root.quaternion.constructor }; // the page's own three (a bare import does not resolve here)
		const log = window.__handQa = { renders: new Map(), on: false };
		const want = ${JSON.stringify(ARM)}, fromRest = Object.fromEntries(want.map(n => [n, new THREE.Quaternion(...SOURCE_REST_QUAT[JOINTS.indexOf(n)]).invert()]));
		const bones = who => { const out = {}; qa.rigs["lowvis-" + who].traverse(n => { const name = n.isBone && n.name.replace(/^mixamorig:?/, ""); if (name && (want.includes(name) || name === "Hips") && !out[name]) out[name] = n; }); return out; };
		const B = Object.fromEntries(${JSON.stringify(WHO)}.map(w => [w, bones(w)]));
		let n = 0;
		root.traverse(node => {
			if (!node.isMesh || !node.userData?.hand) return;
			let who = null; for (let p = node; p; p = p.parent) { const id = p.userData?.characterPick; if (id) { who = id.replace(/^lowvis-/, ""); break; } }
			if (!who || !B[who]) return;
			n++;
			node.frustumCulled = false; // a hand out of the camera's view is recorded too
			node.onBeforeRender = (renderer, scene, camera) => {
				if (!log.on) return;
				const key = renderer.info.render.frame + "|" + camera.uuid + "|" + (renderer.domElement?.width ?? 0) + "|" + log.tick;
				let r = log.renders.get(key);
				if (!r) log.renders.set(key, r = { key, at: performance.now(), tl: qa.tlFrame, drawn: {} });
				if (!r.drawn[who]) {
					const pose = {}, p = new THREE.Vector3(), q = new THREE.Quaternion();
					for (const [name, b] of Object.entries(B[who])) { b.getWorldPosition(p); b.getWorldQuaternion(q); if (fromRest[name]) q.multiply(fromRest[name]); pose[name] = { p: p.toArray(), q: q.toArray() }; }
					r.drawn[who] = { tags: [], pose };
				}
				r.drawn[who].tags.push(node.userData.hand);
			};
		});
		log.tick = 0;
		return n;
	})()`);
	assert.ok(parts >= 8, `the looks' hand parts are found (${parts})`);
	const take = async () => evaluate(`(() => { const l = window.__handQa, out = [...l.renders.values()]; l.renders = new Map(); l.tick++; return out; })()`);
	/** The clip frame whose pose a render drew (hips and wrists, arm turns), and how far it is from it. */
	const match = (who, pose) => { let best = null; for (let f = 0; f < F; f++) { let d = 0; for (const j of ["Hips", "LeftHand", "RightHand"]) d += Math.hypot(...pose[j].p.map((v, k) => v - P(who, f, j)[k])); for (const j of ARM) d += 0.01 * angle(pose[j].q, Q(who, f, j)); if (!best || d < best.d) best = { f, d }; } return best; };
	const sides = tags => ({ Left: tags.includes("Left:fist") ? 1 : 0, Right: tags.includes("Right:fist") ? 1 : 0, both: ["Left", "Right"].every(s => tags.includes(`${s}:fist`) !== tags.includes(`${s}:open`)) });
	const stats = {};
	/** Checks every recorded render: one shape per hand, closed exactly where the matched clip frame holds. */
	function judge(label, renders, expectFrame = null) {
		const s = stats[label] = { renders: renders.length, handFrames: 0, held: 0, closedHeld: 0, closedFree: 0, worstMatch: 0, worstArm: 0 };
		for (const r of renders) for (const [who, d] of Object.entries(r.drawn)) {
			const m = expectFrame != null ? { f: expectFrame(r), d: 0 } : match(who, d.pose), x = sides(d.tags), bits = holdsOf(who, m.f);
			assert.ok(x.both, `${label}: each hand of ${who} drawn in one shape (${d.tags.join(",")})`);
			s.worstMatch = Math.max(s.worstMatch, m.d);
			for (const j of ARM) s.worstArm = Math.max(s.worstArm, angle(d.pose[j].q, Q(who, m.f, j)));
			for (const [side, bit] of [["Left", 1], ["Right", 2]]) {
				s.handFrames++;
				if (bits & bit) { s.held++; if (x[side]) s.closedHeld++; } else if (x[side]) s.closedFree++;
				assert.equal(x[side], bits & bit ? 1 : 0, `${label}: ${who} ${side} hand at clip frame ${m.f} is drawn ${x[side] ? "closed" : "open"}, the clip says ${bits & bit ? "held" : "free"}`);
			}
		}
		console.log(label, JSON.stringify(s));
	}
	const scrub = async (frames, clipFrame = f => f, label) => {
		const renders = [];
		for (const f of frames) {
			// the stage draws on demand: come to the frame from another one while recording, and keep the last render
			await evaluate(`(async () => { const to = async f => { window.__cozyclay.scrub(f); for (let i = 0; i < 240 && window.__cozyclay.tlFrame !== f; i++) await new Promise(r => requestAnimationFrame(r)); for (let i = 0; i < 4; i++) await new Promise(r => requestAnimationFrame(r)); }; window.__cozyclay.pause(); await to(${(f + 7) % (frames.at(-1) + 1)}); window.__handQa.on = true; window.__handQa.tick++; await to(${f}); window.__handQa.on = false; })()`);
			const got = await take();
			assert.ok(got.length, `${label}: frame ${f} rendered`);
			renders.push(...got.slice(-1).map(r => ({ ...r, want: clipFrame(f) })));
		}
		judge(label, renders, r => r.want);
	};
	const all = Array.from({ length: F }, (_, f) => f);
	await scrub(all, f => f, "every frame scrubbed");
	// normal speed: the frames the playback renders, matched to the clip by pose
	await evaluate(`(async () => { const qa = window.__cozyclay; qa.scrub(0); for (let i = 0; i < 60; i++) await new Promise(r => requestAnimationFrame(r)); window.__handQa.on = true; qa.setPlaying(true); await new Promise(r => setTimeout(r, ${Math.round(F / 24 * 1000) - 300})); qa.pause(); window.__handQa.on = false; })()`);
	const played = await take();
	assert.ok(played.length > F / 3, `the playback renders frames (${played.length})`);
	judge("normal speed", played);
	// a timing edit of each take: twice the speed, so timeline frame f draws the clip's frame 2f; then reset
	for (const w of WHO) await act("motion.setSegmentSpeed", { characterId: `lowvis-${w}`, segmentId: "motion-0", speed: 2 });
	await scrub(Array.from({ length: F / 2 }, (_, f) => f), f => 2 * f, "twice the speed");
	for (const w of WHO) await act("motion.resetTiming", { characterId: `lowvis-${w}` });
	await scrub([0, 20, 23, 24, 25, 40, 71, 72, 73, 95], f => f, "timing reset");
	// the shot capture (the export's render) on frames around the take and the let-go
	const capture = [];
	for (const f of [9, 20, 23, 24, 25, 50, 71, 72, 73, 90]) {
		await evaluate(`(async () => { window.__cozyclay.scrub(${f}); for (let i = 0; i < 240 && window.__cozyclay.tlFrame !== ${f}; i++) await new Promise(r => requestAnimationFrame(r)); for (let i = 0; i < 3; i++) await new Promise(r => requestAnimationFrame(r)); window.__handQa.on = true; window.__handQa.tick++; window.__cozyclay.capturePlate(); window.__handQa.on = false; })()`);
		const got = await take();
		assert.ok(got.length, `the capture of frame ${f} renders the hands`);
		capture.push(...got.map(r => ({ ...r, want: f })));
	}
	judge("shot capture", capture, r => r.want);
	// an exported video: every frame it renders, matched by pose
	const video = await evaluate(`(async () => { window.__handQa.on = true; const r = await window.__cozyclay.exportShotVideo({ download: false }); window.__handQa.on = false; return { frames: r?.frameCount, bytes: r?.blob?.size ?? 0 }; })()`);
	const exported = await take();
	assert.ok(video.bytes > 0 && exported.length >= video.frames, `the export renders its frames (${exported.length} renders for ${video.frames} frames, ${video.bytes} bytes)`);
	judge("exported video", exported);
	console.log(JSON.stringify({ stats, video }));
	assert.equal(pageErrors.length, 0, pageErrors.join("\n"));
	console.log("PASS qa-hand-closed-browser");
} finally {
	ws.close();
}
