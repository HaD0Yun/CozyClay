// verify_result's visual: the one image the agent asks to see. "frame" and "plan" are captures;
// "contact_sheet" tiles frames spread evenly, picked from the installed take's beats
// (frames: "beats") or named (frames: [f, ...]), seen by the shot camera or by views of its own
// (views, focus, trail); "closeup" shows 1-4 objects from three cameras of its own; "trace" plots hand heights and distances of the take over the range (C11).
// The beats, the views and the trace read one lenient compile of the take's stored spec, as motion.qa does, on the rig at
// the size the take was made for (take.scale), made and read by the kernel (src/kernel/motion-take.js, crate cc-kernel
// motion_take_handle.rs over cc-motion's ports of motion3/views.js, beats.js, sightline.js, refs.js and placedOut).
import { StudioProtocolError } from "./studio-agent-protocol.js";
import { buildContactSheet, drawSheetTiles, paintDots, renderShotSheet, sampleContactSheetFrames, sheetGrid, viewTileSide } from "./studio-contact-sheet.js";
import { blockersAt, beatFrames, cameraAt, checkRef, clampFrames, closeTake, depthViews, HIDDEN_SHARE, openTake, projectPoints, trailPoints, traceSeries, TRACE_COLORS, viewCameras } from "./kernel/motion-take.js";
import { bodyScale } from "./lowvis/studio/figure.js";
import { GHOST_COLORS, sheetGhostSettings } from "./view-ghosts.js";
import { publishSheet } from "./agent-progress.js";
import { sheetCaption } from "./workflow/agent-progress-view.js";
import { studioCloseup } from "./studio-closeup.js";
// the trace plot is drawn by the kernel (cc-view page/trace_plot.rs): line series on a dark plot, RGBA rows bottom-up
import { traceRgba } from "./kernel/studio-kernel.js";
// verify_result's lighting check also reads the rendered shot frame; the binding imports it from here.
export { verifyLighting } from "./studio-lighting-check.js";

const rgb = hex => [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16));

/** [first, last] absolute frames of a verify_result range ("whole_clip" or none: the timeline). */
const rangeOf = (range, frameCount) => range && range !== "whole_clip" ? [range.startFrame, range.endFrameExclusive - 1] : [0, frameCount - 1];

/**
 * The first subject character with a compiled take, compiled again by the kernel: { handle, characterId }; { reason }
 * when that take does not compile; null when no subject has one. Close it with doneWith.
 */
function takeCompile(args, s, receipt) {
	for (const id of args.targets ?? receipt?.affectedIds ?? []) {
		const character = s.characters.find(c => c.id === id), take = s.targets.get(id)?.motion;
		if (!character || !take) continue;
		const opened = openTake(take, { model: character.model, records: s.objects });
		if (opened.skip) continue;
		return opened.handle == null ? { reason: opened.reason } : { handle: opened.handle, characterId: id };
	}
	return null;
}

/** `then` run on the compile r, its kernel handle closed after (when `then` answers a promise: once it settles). */
function doneWith(r, then) {
	const close = () => { if (r?.handle != null) closeTake(r.handle); };
	let answer;
	try { answer = then(); } catch (error) { close(); throw error; }
	if (answer?.then) return answer.finally(close);
	close();
	return answer;
}

/** A not-ready refusal, with why the take did not compile when the kernel said. */
const notReady = (message, r) => new StudioProtocolError("TARGET_NOT_READY", r?.reason ? `${message} (${r.reason})` : message);

const listOf = value => value === undefined ? [] : [value].flat();
const round2 = p => p.map(v => Math.round(v * 100) / 100);

/**
 * A contact sheet from views of its own (views.js, on the kernel), a row per view, never the shot
 * camera: each view is placed once for every frame, framed on args.focus (default the whole
 * character) and the trails. A trail is a dot per frame of its ref over the range, so spacing is
 * speed: frames up to the tile's frame solid, later ones faint, the tile's frame ringed. With
 * args.ghosts every tile also draws the take's poses around its frame (the kernel's ghost set, r_visual.rs). args.views
 * are the rendered ones (depthViews); `added` names the view added to them and why. Answers a promise of the image and
 * the ref (the tiles are the kernel's stills, which read back asynchronously); a request it refuses throws at once.
 */
function viewSheet(args, r, { s, frames, span, grid, picks, ports, added }) {
	if (r?.handle == null) throw notReady("views frame a character's compiled take; name a character that has one (run motion.compile first).", r);
	const focus = listOf(args.focus), refs = listOf(args.trail);
	for (const [field, list] of [["focus", focus], ["trail", refs]]) list.forEach((ref, i) => {
		const message = checkRef(r.handle, `${field}[${i}]`, ref);
		if (message !== null) throw new StudioProtocolError("INVALID_ARGUMENT", message);
	});
	const trails = refs.map((ref, i) => ({ ref, color: TRACE_COLORS[i], points: trailPoints(r.handle, ref, span) }));
	const side = viewTileSide(grid), cameras = viewCameras(r.handle, { views: args.views, frames, focus, trails });
	if (!cameras.length) throw new StudioProtocolError("TARGET_NOT_READY", "views found no compiled frame of the take in the range.");
	const cells = cameras.flatMap(cam => frames.map(frame => ({ cam, frame }))), target = args.ghosts ? s.targets.get(r.characterId) : null;
	if (args.ghosts && !target?.rig) throw new StudioProtocolError("TARGET_NOT_READY", "ghosts pose a copy of the character's rig; it has not loaded in the editor yet.");
	// what blocks a view is tested against the solids of the records the take was compiled in (s.objects)
	const seen = [];
	// with args.ghosts the kernel draws the take's poses around the tile's frame into that tile only (cc-view's
	// ghost set), the rig's parent read where the editor stands
	const ghosts = target ? { characterId: r.characterId, take: target.motion, settings: sheetGhostSettings(), at: s.view.frame } : null;
	const tile = async ({ cam: view, frame }, render) => {
		const cam = cameraAt(view, frame), { by: fade } = blockersAt(r.handle, cam.eye, frame, { focus });
		if (fade.length) seen.push({ view: view.name, frame, objects: fade });
		const drawn = await render(frame, { eye: cam.eye, quaternion: cam.quaternion, fovDeg: cam.fovDeg, output: { width: side, height: side }, fade, ...(ghosts ? { ghosts } : {}) });
		const dots = trails.flatMap(t => { const pixels = projectPoints(cam, t.points.map(q => q.p), drawn.width, drawn.height); return t.points.map(({ f }, i) => [f, pixels[i], rgb(t.color)])
			.filter(([, q]) => q).map(([f, [x, y], color]) => ({ x, y, color, r: f === frame ? 4 : 1.5, alpha: f <= frame ? 1 : 0.35, ring: f === frame })); });
		return { ...drawn, data: paintDots(drawn.data, drawn.width, drawn.height, dots) };
	};
	return drawSheetTiles(ports, cells, tile).then(tiles => {
		const sheet = buildContactSheet(tiles, null, grid);
		const views = cameras.map(cam => ({ name: cam.name, eye: round2(cam.eye), target: round2(cam.target), ...(cam.ride ? { rides: "focus" } : {}) }));
		const ref = { frames, layout: grid.layout, views, ...(added ? { addedView: added } : {}), focus: focus.length ? focus : "character", ...(trails.length ? { trails: trails.map(({ ref: of, color }) => ({ ref: of, color })) } : {}), ...(picks ? { picks } : {}),
			...(seen.length ? { seeThrough: seen } : {}),
			...(target ? { ghosts: { ...sheetGhostSettings(), ...GHOST_COLORS } } : {}) };
		return [{ dataUrl: ports.encodePng(sheet.data, sheet), width: sheet.width, height: sheet.height, frames, layout: grid.layout, views: views.map(v => v.name) }, ref];
	});
}

/** The sheet frames a scene body hides at least HIDDEN_SHARE of the character from the shot camera: { hidden, hint }, or nothing. */
function shotHidden(r, frames, ports, scene) {
	if (r?.handle == null || !scene || typeof ports.sampleStateAt !== "function") return {};
	// the take's joints where the stage draws the character now (placedOut), tested against the solids of scene.objects
	const character = scene.characters?.find(c => c.id === r.characterId);
	const place = character ? { x: character.x, y: character.y, z: character.z, rot: character.rot, scale: character.scale, bodyScale: bodyScale(character) } : undefined, records = scene.objects ?? [];
	const hidden = frames.flatMap(f => {
		const at = (ports.sampleStateAt(f, scene)?.camera ?? scene.camera)?.position;
		if (!at) return [];
		const { share, by } = blockersAt(r.handle, [at.x, at.y, at.z], f, { place, records });
		return share >= HIDDEN_SHARE ? [{ f, share, by }] : [];
	});
	return hidden.length ? { hidden, hint: "Scene bodies hide the character from the shot camera on these frames, so these tiles do not show the motion. Add views (own cameras draw what blocks them see-through) to check it, and move the shot camera if the export must show it." } : {};
}

/** Answers args.visual into result.visualRefs and keeps the image for resolve_studio_image. */
export function studioVisual(args, { s, receipt, result, images, ports, scene, checkShotFrames }) {
	const keep = (image, ref) => {
		const imageId = crypto.randomUUID();
		images.set(imageId, { ...image, revision: s.revision, receiptId: result.receiptId });
		result.visualRefs.push({ imageId, ...ref });
		// the user sees what the agent looked at (agent-progress.js: the agent panel's progress card)
		const kind = image.kind ?? (args.visual === "contact_sheet" ? "contact sheet" : args.visual);
		publishSheet({ characterId: args.targets?.[0] ?? receipt?.affectedIds?.[0] ?? null, dataUrl: image.dataUrl, width: image.width, height: image.height,
			caption: sheetCaption({ kind, views: image.views ?? [], frames: image.frames ?? [] }), frames: image.frames ?? [] });
	};
	if (args.visual !== "contact_sheet" && (args.views || args.focus || args.trail)) throw new StudioProtocolError("INVALID_ARGUMENT", 'views, focus and trail shape a contact sheet; send visual: "contact_sheet".');
	if (args.ghosts && (args.visual !== "contact_sheet" || !args.views)) throw new StudioProtocolError("INVALID_ARGUMENT", 'ghosts are drawn on a contact sheet from views of its own; send visual: "contact_sheet" with views, e.g. ["side"].');
	if (!args.views && (args.focus || args.trail)) throw new StudioProtocolError("INVALID_ARGUMENT", 'focus and trail are drawn by views of its own; add views, e.g. ["front", "side"] (the shot camera stays the user\'s).');
	if (args.visual === "contact_sheet") {
		// One image of frames across the range, each rendered through the export
		// path, which puts the playhead pose, shot camera and props back.
		const span = rangeOf(args.range, s.frameCount), r = args.frames === "beats" || args.views ? takeCompile(args, s, receipt) : null;
		return doneWith(r, () => {
			let frames = sampleContactSheetFrames(args.range, s.frameCount), picks, adjusted;
			// named frames past the range are drawn at its nearest end, and visualRefs[0].adjusted says so (lenient.js)
			if (Array.isArray(args.frames)) ({ frames, adjusted } = clampFrames(args.frames, span));
			// the take's grabs and releases, actions, beat starts and worst QA frames, then even fill; no take: the even frames
			else if (args.frames === "beats") ({ frames, picks } = beatFrames(r?.handle, span, frames));
			// Project the same poses and camera keys as the tiles, including adjusted and beat frames.
			if (!args.views) checkShotFrames?.(frames);
			// Views of its own always include two that look across each other (views.js depthViews).
			const depth = args.views ? depthViews(args.views) : null, grid = sheetGrid(frames.length, depth?.views.length ?? 0);
			const said = ref => (adjusted ? { ...ref, adjusted } : ref);
			// the tiles are the kernel's stills (App.jsx renderFrameBuffer, src/kernel/r-visual.js): the sheet is a promise the
			// binding waits for, as for the motion checks
			if (depth) return viewSheet({ ...args, views: depth.views }, r, { s, frames, span, grid, picks, ports, added: depth.added }).then(([image, ref]) => keep(image, said(ref)));
			const shot = r ?? takeCompile(args, s, receipt), hidden = doneWith(shot === r ? null : shot, () => shotHidden(shot, frames, ports, scene));
			return renderShotSheet(ports, frames, grid).then(sheet => {
				return keep({ dataUrl: ports.encodePng(sheet.data, sheet), width: sheet.width, height: sheet.height, frames, layout: grid.layout }, said({ frames, layout: grid.layout, ...(picks ? { picks } : {}), ...hidden }));
			});
		});
	}
	// the closeup awaits the kernel's panes (src/kernel/r-close.js): a promise the binding waits for
	if (args.visual === "closeup") return studioCloseup(args, { s, receipt, ports }).then(([image, ref]) => keep(image, ref));
	if (args.visual === "trace") {
		const r = takeCompile(args, s, receipt);
		if (r?.handle == null) throw notReady("visual trace plots a character's compiled take; name a character that has one (run motion.compile first).", r);
		// marks: the beat starts, then the grab and release frames
		const { range, series, marks } = doneWith(r, () => traceSeries(r.handle, rangeOf(args.range, s.frameCount)));
		const plot = traceRgba(series, range, { marks });
		return keep({ dataUrl: ports.encodePng(plot.data, plot), width: plot.width, height: plot.height, kind: "trace" },
			{ kind: "trace", range, series: series.map(({ values, ...summary }) => summary) });
	}
	// A frame is the shot camera's view; a plan is the Top View, the set from above
	// with names and the shot camera's wedge.
	const capture = args.visual === "plan" ? (ports.capturePlan ?? (() => { throw new StudioProtocolError("CAPABILITY_MISSING", "This editor cannot render the top view."); }))() : ports.capture();
	// GPU readback can finish after the command returns. The binding waits on the
	// returned promise before handing out the image ID to the agent or CLI.
	const publish = image => keep(image, args.visual === "plan" ? { kind: "plan" } : {});
	return capture?.then ? capture.then(publish) : publish(capture);
}
