// A motion's scene and install for a human project on the native scene kernel (CONTRACT-HUMAN.md 4.2, 4.4): the
// page's describe answer and the editor actions src/lowvis/studio/install.js runs, made from the kernel's document
// with the Studio's own record functions, so the motion writer and the lowvis engine run in Node with no page. The
// install's edits are kept on a copy of the scene and handed to the kernel as patch ops (CONTRACT.md 7.1), which its
// `fulfil` call writes in one transaction. Nothing here makes or judges motion (root rules 1, 4): each action does what
// the Studio's command does to its records, and an action no human motion's install needs is refused by name.
//
// The Studio's record functions are loaded on first use. src/scene-objects.js (and src/scenes.js through it) loads
// three.js, which a source checkout has and the npm package does not (test/verify-package-agent-imports.mjs keeps the
// sidecar's imports off it): a human project's kernel path runs from a source checkout only, as the kernel binary it
// needs is built there (kernel-process.mjs). These modules are loaded by a computed address (fromSource), so the
// package's import walk does not count a path the package's sidecar never takes, and a run without three.js is told
// so in words.
//
// The drawn parts the writer is told of a thing (describe { parts: true }) are measured as the page measures them,
// with the Studio's own functions and no page: the meshes the Studio builds of a sculpt recipe (src/sculpt-geometry.js
// buildSculptGroup; geometry only, nothing is drawn) under the object's scale, read by src/lowvis/studio/tops.js
// objectParts. So a thing of any sculpt shape is told by its parts, as on the page.

const clone = value => (value === undefined ? undefined : JSON.parse(JSON.stringify(value)));
const activeScene = doc => { const all = doc?.scenes?.scenes ?? []; return all.find(s => s.id === doc?.scenes?.activeSceneId) ?? all[0] ?? null; };
const refused = (code, message) => Object.assign(new Error(message), { code });
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

const missing = (path, error) => Object.assign(new Error(`a human project's install needs the Studio's records (${path}, with three.js), which only a source checkout of CozyClay has: ${error.message}`), { code: "CAPABILITY_MISSING" });
const fromSource = path => import(new URL(`../../${path}`, import.meta.url).href).catch(error => { throw missing(path, error); });
// three.js itself, the one module the Studio's files above load (the same address, so the same classes)
const threeJs = () => Promise.resolve().then(() => import(import.meta.resolve("three"))).catch(error => { throw missing("three", error); });
let loaded = null;
async function studio() {
	loaded ??= Promise.all([...[
		"src/scene-objects.js", "src/scenes.js", "src/scene-form.js", "src/object-made.js", "src/motion3/rigs/index.js", "src/motion-v4/track/codec.js",
		"src/motion-v4/track/literal.js", "src/domains/motion/take-source.js", "src/lowvis/studio/figure.js", "src/sculpt-geometry.js", "src/lowvis/studio/tops.js",
		"src/lowvis/studio/gaps.js",
	].map(fromSource), threeJs()]).then(([objects, scenes, form, made, rigs, codec, literal, take, figure, geometry, tops, gaps, three]) => ({
		createSculptObject: objects.createSculptObject, createSceneObject: objects.createSceneObject, updateSceneObject: objects.updateSceneObject,
		setSceneObjectAttach: objects.setSceneObjectAttach, setSceneObjectParent: objects.setSceneObjectParent, removeSceneObject: objects.removeSceneObject,
		createCharacterEntry: scenes.createCharacterEntry, lookForForm: form.lookForForm, madeArgs: made.madeArgs, skeletonFor: rigs.skeletonFor,
		decodeRawTrack: codec.decodeRawTrack, placedTake: literal.placedTake, takeSource: take.takeSource, normalizeTakeSource: take.normalizeTakeSource,
		bodyScale: figure.bodyScale, buildSculptGroup: geometry.buildSculptGroup, objectParts: tops.objectParts, Group: three.Group, material: new three.MeshBasicMaterial(),
		contactGaps: gaps.contactGaps, Mesh: three.Mesh, SphereGeometry: three.SphereGeometry, BoxGeometry: three.BoxGeometry,
	}));
	return loaded;
}

const measured = new Map(); // recipe and scale -> the drawn parts measured of them (a describe is read before every compile)
/**
 * The drawn parts of a sculpt object as the page's describe { parts: true } answers them (src/lowvis/studio/tops.js
 * objectParts: one box per drawn mesh, in the object's own frame from its origin, the object's scale applied, merged
 * down to its limit), measured on the meshes the Studio builds of the object's recipe; null for an object that is no
 * sculpt or is hidden (the page measures what it draws), and when the meshes could not be built: the writer is then
 * told that object's box alone, with no shape (src/lowvis/studio/scene.js ids.unmeasured).
 */
export function drawnParts(row, { buildSculptGroup, objectParts, Group, material }) {
	if (row?.renderer !== "sculpt" || row.hidden || !Array.isArray(row.recipe?.parts) || !row.recipe.parts.length) return null;
	const scale = [row.scaleX ?? 1, row.scaleY ?? 1, row.scaleZ ?? 1], key = JSON.stringify([row.recipe, scale]);
	if (!measured.has(key)) {
		let parts = null;
		try {
			const root = new Group();
			root.scale.set(...scale);
			root.add(buildSculptGroup(row.recipe, { materialFor: () => material }));
			parts = objectParts(root);
		} catch { /* not measured */ }
		if (measured.size >= 512) measured.clear();
		measured.set(key, parts?.length ? JSON.stringify(parts) : null);
	}
	const kept = measured.get(key);
	return kept ? JSON.parse(kept) : null;
}

/**
 * What the Studio draws of the objects, as the groups the page's contact_gaps query reads (src/lowvis/studio/gaps.js):
 * one group per shown object, tagged with its id and scaled as the object is (gaps.js measures in the object's own
 * frame, its base pivot and turn left out, so the group's place and turn do not matter), holding the meshes the Studio
 * builds of it: a sculpt's recipe (buildSculptGroup), and a sphere or a cube, the two primitives a motion's install
 * adds as stand-ins (src/lowvis/studio/install.js addStandIn), as src/props.jsx Primitive draws them (a 0.5 m sphere
 * of 28 x 18 segments, a 1 m box, both lifted 0.5 m onto the base pivot). An object of another renderer draws no mesh
 * here, so the query answers it not drawn.
 */
export function drawnGroups(objects, S) {
	const root = new S.Group();
	for (const row of objects ?? []) {
		if (!row?.id || row.hidden) continue;
		const group = new S.Group();
		group.userData.sceneObjectId = row.id;
		group.scale.set(row.scaleX ?? 1, row.scaleY ?? 1, row.scaleZ ?? 1);
		const mesh = row.renderer === "sphere" ? new S.Mesh(new S.SphereGeometry(0.5, 28, 18), S.material) : row.renderer === "cube" ? new S.Mesh(new S.BoxGeometry(1, 1, 1), S.material) : null;
		if (mesh) { mesh.position.set(0, 0.5, 0); group.add(mesh); }
		else if (row.renderer === "sculpt" && Array.isArray(row.recipe?.parts) && row.recipe.parts.length) try { group.add(S.buildSculptGroup(row.recipe, { materialFor: () => S.material })); } catch { /* not built: answered not drawn */ }
		root.add(group);
	}
	return root;
}

/**
 * kernelEditor({ document, ask, figure }) -> { invoke(action, args), describe(args), contactGaps(args), ops(), state }
 * document: the kernel's document as `doc` answers it; ask: the stored ask ({ id, who }); figure: the look name the
 * Studio would answer in describe (figure.js). describe(args) answers what the page's describe command answers, as far
 * as studioScene and keptTakes read it, from the scene as the actions have left it (people the ask does not name are
 * left out of the characters the writer may animate). invoke runs one editor action on that scene and answers its
 * receipt ({ affectedIds, authored: true }); a refusal throws { code, message }. ops() is the patch that turns the
 * kernel's scene into this one, with a `timeline` op when the longest take is longer than the timeline.
 * contactGaps(args) answers the page's contact_gaps query (gaps.js) on the scene as the actions have left it, measured
 * on drawnGroups: how far the places a motion's bodies meet each object are from its drawn look (motion-fit.mjs installFit).
 */
export async function kernelEditor({ document, ask, figure }) {
	const S = await studio();
	const scene = activeScene(document);
	if (!scene) throw refused("INVALID_DOCUMENT", "the document has no scene");
	const form = document.form ?? "human";
	const state = { objects: clone(scene.objects ?? []), characters: clone(scene.stage?.characters ?? []), frameCount: scene.shotDocument?.frameCount ?? 360 };
	const start = { objects: clone(state.objects), characters: clone(state.characters), frameCount: state.frameCount };
	const who = new Set(Array.isArray(ask?.who) ? ask.who.map(w => (typeof w === "string" ? w : w?.id)).filter(Boolean) : []);
	let made = 0;
	const fresh = kind => `${kind}-${ask.id}-${++made}`;
	const object = id => state.objects.find(row => row.id === id) ?? (() => { throw refused("STALE_TARGET", `Object ${id} is not in this scene.`); })();
	const character = id => state.characters.find(row => row.id === id) ?? (() => { throw refused("STALE_TARGET", `Character ${id} is not in this scene.`); })();
	const receipt = ids => ({ affectedIds: ids, authored: true });
	// a new object says who made it, as the Studio stamps a write an agent's command makes (src/object-made.js stampWrite);
	// the turn number the page's ledger would add is not known here and is left out
	const stamped = row => { const { made: own, note, ...rest } = row; return { ...rest, made: { by: "agent", ...own }, ...(note === undefined ? {} : { note }) }; };
	const putCharacter = (id, next) => { state.characters = state.characters.map((row, i) => (row.id === id ? S.createCharacterEntry(next(row), i) : row)); };

	const actions = {
		// src/commands/object-sculpt.js: a new sculpt (createSculptObject, updateSceneObject, the made mark), or a whole
		// recipe on an existing one (updateSceneObject with the recipe)
		"object.sculpt": args => {
			if (args.edits !== undefined) throw refused("UNSUPPORTED", "object.sculpt with edits is not written for the kernel's install");
			if (args.id !== undefined) {
				const target = object(args.id);
				if (target.renderer !== "sculpt") throw refused("UNSUPPORTED", `object.sculpt on a ${target.renderer} is not written for the kernel's install`);
				state.objects = S.updateSceneObject(state.objects, args.id, { ...(args.placement ?? {}), ...(args.name === undefined ? {} : { name: args.name }), recipe: args.recipe });
				return receipt([args.id]);
			}
			const madeOne = S.createSculptObject({ recipe: args.recipe, name: args.name }, state.objects, args.placement);
			if (!madeOne?.object) throw refused("INVALID_ARGUMENT", `Recipe refused: ${madeOne?.error ?? "unknown reason"}`);
			const id = fresh("sculpt"), row = stamped({ ...S.updateSceneObject([{ ...madeOne.object, id }], id, { ...(args.placement ?? {}), ...(args.name === undefined ? {} : { name: args.name }) })[0], ...S.madeArgs(args) });
			state.objects = [...state.objects, row];
			return receipt([id]);
		},
		// src/commands/objects.js object.add: createSceneObject of the kind, placed and named
		"object.add": args => {
			const madeOne = S.createSceneObject(args.kind, state.objects, args.placement, args.text);
			if (!madeOne) throw refused("INVALID_ARGUMENT", `Unknown object kind: ${args.kind}`);
			const id = fresh("object"), row = stamped({ ...S.updateSceneObject([{ ...madeOne, id }], id, { ...(args.placement ?? {}), ...(args.name === undefined ? {} : { name: args.name }) })[0], ...S.madeArgs(args) });
			state.objects = [...state.objects, row];
			return receipt([id]);
		},
		"object.update": args => { object(args.id); state.objects = S.updateSceneObject(state.objects, args.id, args.patch); return receipt([args.id]); },
		"object.remove": args => { for (const id of args.ids ?? []) object(id); state.objects = (args.ids ?? []).reduce((rows, id) => S.removeSceneObject(rows, id), state.objects); return receipt([...(args.ids ?? [])]); },
		// src/domains/objects.js attachSceneObject with the install's local place (the frame's numbers given, nothing converted);
		// a detach puts the object back in the world (the install sets its world place with the object.update after it)
		"object.attach": args => {
			object(args.objectId); character(args.characterId);
			if (!args.local) throw refused("UNSUPPORTED", "object.attach without a local place needs the page's drawn bone, which the kernel's install has not");
			const placement = Object.fromEntries(["x", "y", "z", "rotX", "rot", "rotZ"].map(key => [key, Number.isFinite(args.local[key]) ? args.local[key] : 0]));
			state.objects = S.updateSceneObject(S.setSceneObjectAttach(state.objects, args.objectId, { characterId: args.characterId, bone: args.bone ?? null }), args.objectId, placement);
			return receipt([args.objectId]);
		},
		"object.detach": args => {
			const row = object(args.objectId);
			if (!row.attach && !row.parent) throw refused("TARGET_NOT_READY", `${row.name || args.objectId} is not attached to a character or in a group.`);
			state.objects = S.setSceneObjectParent(S.setSceneObjectAttach(state.objects, args.objectId, null), args.objectId, null);
			return receipt([args.objectId]);
		},
		// src/commands/cast.js character.add: the model given, the look of the project's form, createCharacterEntry
		"character.add": args => {
			const value = { ...args.character };
			if (!Object.hasOwn(value, "look")) value.look = S.lookForForm(form);
			if (state.characters.some(row => row.id === value.id)) throw refused("INVALID_ARGUMENT", "Character id already exists.");
			state.characters = [...state.characters, S.createCharacterEntry(value, state.characters.length)];
			who.add(value.id);
			return receipt([value.id]);
		},
		"character.update": args => { character(args.characterId); putCharacter(args.characterId, row => ({ ...row, ...args.patch })); return receipt([args.characterId]); },
		"character.clearWaypoints": args => { character(args.characterId); putCharacter(args.characterId, row => ({ ...row, layer: { ...row.layer, waypoints: [] } })); return receipt([args.characterId]); },
		"character.remove": args => { character(args.characterId); state.characters = state.characters.filter(row => row.id !== args.characterId); return receipt([args.characterId]); },
		// src/motion-v4/editor/install-action.js:31-44, then what a save writes of the take (take-source.js takeSource,
		// normalizeTakeSource); the timeline grows to the take, never shrinks (src/domains/cast.js:688-694)
		"motion.v4.install": args => {
			const row = character(args.characterId), sk = S.skeletonFor(row.model), encoded = args.raw, of = Number.isFinite(encoded?.scale) ? encoded.scale : 1;
			if (Math.abs(S.bodyScale(row) - of) > 1e-6) throw refused("INVALID_ARGUMENT", `the take is of scale ${of}, the character stands ${S.bodyScale(row)}`);
			const raw = S.decodeRawTrack(encoded, sk), F = raw.frameCount, placement = { position: [row.x ?? 0, row.y ?? 0, row.z ?? 0], yaw: row.rot ?? 0 };
			const spec = { schema: "cozyclay.motion-spec.v1", fps: 24, frames: F, ...(args.label ? { label: args.label } : {}), raw: encoded, ...(args.lowvis ? { lowvis: clone(args.lowvis) } : {}) };
			const take = { ...S.placedTake(raw, placement, { spec, prompt: args.label ?? "v4 raw take" }), frames: F };
			const saved = S.normalizeTakeSource({ ...S.takeSource(take, state.objects), takeId: `take-${ask.id}-${args.characterId}` });
			if (!saved) throw refused("INVALID_ARGUMENT", "the take does not normalize as a saved take");
			putCharacter(args.characterId, r => ({ ...r, motionTake: saved }));
			state.frameCount = Math.max(state.frameCount, F);
			return receipt([args.characterId]);
		},
	};

	async function invoke(action, args = {}) {
		const run = actions[action];
		if (!run) throw refused("UNSUPPORTED", `the editor action ${action} is not written for the kernel's install`);
		return run(args);
	}

	/** The page's describe answer from the scene as it is now (CONTRACT-HUMAN.md 4.2). */
	function describe(args = {}) {
		const now = { ...scene, objects: state.objects, stage: { ...scene.stage, characters: state.characters }, shotDocument: scene.shotDocument ? { ...scene.shotDocument, frameCount: state.frameCount } : scene.shotDocument };
		const scenes = (document.scenes?.scenes ?? []).map(s => (s.id === scene.id ? now : s));
		// the rig figures the ask names (all of them when it names none) and the bodies this install added
		const mine = row => row?.model === "x-bot-tpose" && (!who.size || who.has(row.id));
		const objects = args?.parts === true ? state.objects.map(row => { const parts = drawnParts(row, S); return parts ? { ...row, parts } : row; }) : state.objects;
		return { document: { version: document.scenes?.version, activeSceneId: scene.id, scenes }, sceneName: scene.name ?? "", figure, characters: state.characters.filter(mine), objects };
	}

	/** The patch from the kernel's scene to this one: removes, sets (whole fields; unset for a field gone), adds in order. */
	function ops() {
		const out = [];
		for (const [collection, key] of [["objects", "objects"], ["characters", "characters"]]) {
			const was = new Map(start[key].map(row => [row.id, row])), now = new Map(state[key].map(row => [row.id, row]));
			for (const id of was.keys()) if (!now.has(id)) out.push({ op: "remove", in: collection, id });
			for (const [id, row] of now) {
				const old = was.get(id);
				if (!old) continue;
				const fields = Object.fromEntries(Object.entries(row).filter(([k, v]) => !same(v, old[k])));
				const gone = Object.keys(old).filter(k => !(k in row));
				if (Object.keys(fields).length) out.push({ op: "set", in: collection, id, fields });
				if (gone.length) out.push({ op: "unset", in: collection, id, keys: gone });
			}
			for (const [id, row] of now) if (!was.has(id)) out.push({ op: "add", in: collection, record: row, before: null });
		}
		if (state.frameCount > start.frameCount) out.push({ op: "timeline", frameCount: state.frameCount });
		return out;
	}

	/** The page's contact_gaps query on the scene as it is now (gaps.js contactGaps over drawnGroups). */
	const contactGaps = (args = {}) => S.contactGaps(() => drawnGroups(state.objects, S))(args);

	return { invoke, describe, contactGaps, ops, state };
}
