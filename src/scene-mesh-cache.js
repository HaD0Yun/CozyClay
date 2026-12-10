// Session cache for imported mesh props.
//
// A stored mesh asset id (`mesh-...`) maps to one parsed three.js scene graph.
// The bytes are decoded once per session and the graph is shared by every user
// of that id; callers clone it before they change it. Loading is async, so
// React components subscribe and re-render when the graph arrives. Until then a
// mesh prop draws as a grey placeholder box of its stored size.
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import { DRACOLoader } from "three/examples/jsm/loaders/DRACOLoader.js";
import { MeshoptDecoder } from "three/examples/jsm/libs/meshopt_decoder.module.js";
import { OBJLoader } from "three/examples/jsm/loaders/OBJLoader.js";
import { FBXLoader } from "three/examples/jsm/loaders/FBXLoader.js";
import { getAsset, isMeshAssetId, isSupportedMeshType, openAssetDb } from "./scene-assets.js";
import { decodeObjText } from "./scene-mesh.js";
import { arrayBufferOf } from "./scene-fbx.js";
import { forgetSolidModel, registerSolidModel } from "./kernel/solid-kernel.js";

// three.js owns the bundled decoder URLs, including the Vite-emitted WASM.
// Reuse one Draco worker pool for every imported asset.
const gltfLoader = new GLTFLoader().setDRACOLoader(new DRACOLoader()).setMeshoptDecoder(MeshoptDecoder);

/** A mesh scene cache; the options are seams that tests replace. */
export function createMeshSceneCache({
	getRecord = async (id) => getAsset(await openSharedAssetDb(), id),
	parseGlb = (bytes) => gltfLoader.parseAsync(arrayBufferOf(bytes), ""),
	parseObj = (text) => new OBJLoader().parse(text),
	parseFbx = (bytes) => new FBXLoader().parse(arrayBufferOf(bytes), ""),
	// The kernel's drawn-shape measures read the same file (kernel/solid-kernel.js): handed over once it parses here.
	registerSolid = registerSolidModel,
	forgetSolid = forgetSolidModel,
} = {}) {
	const entries = new Map();

	function entryFor(id) {
		let entry = entries.get(id);
		if (!entry) {
			entry = { scene: null, promise: null, listeners: new Set(), generation: 0, evicted: false, record: null, failed: false };
			entries.set(id, entry);
		}
		return entry;
	}

	function notify(entry) {
		for (const listener of [...entry.listeners]) listener(entry.scene);
	}

	/** The parsed scene for `id`, decoded once and shared by every caller.
	 * Callers must clone it before they fit, clay-tint or parent it, because the
	 * cached graph is the one every other prop of this id uses; it keeps the
	 * original materials and the file's own pivot. `record` (the asset itself)
	 * parses bytes not stored yet, so an import can check them before saving. */
	function loadMeshScene(id, record = null) {
		if (typeof id !== "string" || !id) return Promise.resolve(null);
		const entry = entryFor(id);
		if (entry.evicted) return Promise.resolve(null);
		if (entry.scene) return Promise.resolve(entry.scene);
		if (!entry.promise) {
			const generation = entry.generation;
			entry.promise = (async () => {
				const asset = entry.record ?? record ?? (await getRecord(id));
				if (!asset || entry.evicted || entry.generation !== generation) return null;
				if (!isMeshAssetId(asset.id) && !isSupportedMeshType(asset.type)) return null;
				entry.record = asset;
				const type = String(asset.type ?? "").toLowerCase();
				let scene;
				if (type === "model/obj") scene = await parseObj(decodeObjText(asset.bytes));
				else if (type === "model/fbx") scene = await parseFbx(asset.bytes);
				else if (type === "model/gltf-binary") scene = (await parseGlb(asset.bytes))?.scene ?? null;
				else return null;
				if (!scene || entry.evicted || entry.generation !== generation) return null;
				entry.scene = scene;
				entry.failed = false;
				registerSolid(id, asset);
				notify(entry);
				return scene;
			})().catch((error) => {
				console.warn(`Could not load mesh asset ${id}:`, error);
				entry.failed = true;
				return null;
			}).finally(() => {
				if (entry.generation === generation) entry.promise = null;
			});
		}
		return entry.promise;
	}

	/** Listen for the graph of `id`; the listener gets the cached original (clone it) or null. */
	function subscribeToMeshScene(id, listener) {
		if (typeof id !== "string" || !id) return () => {};
		const entry = entryFor(id);
		entry.listeners.add(listener);
		if (entry.scene) listener(entry.scene);
		else loadMeshScene(id);
		return () => {
			entry.listeners.delete(listener);
		};
	}

	/** Forget the bytes of a deleted asset without dropping mounted subscribers. */
	function evictMeshScene(id) {
		const entry = entries.get(id);
		if (!entry) return;
		entry.generation += 1;
		entry.evicted = true;
		entry.scene = null;
		entry.record = null;
		entry.promise = null;
		entry.failed = false;
		forgetSolid(id);
		notify(entry);
	}

	/** The parsed scene if it is already here, else null; never starts a load (a sight-line test reads it). */
	function loadedMeshScene(id) {
		return entries.get(id)?.scene ?? null;
	}

	/** Drop every entry (a test harness or a hard reload). */
	function clearMeshScenes() {
		for (const id of entries.keys()) forgetSolid(id);
		entries.clear();
	}

	return { loadMeshScene, loadedMeshScene, subscribeToMeshScene, evictMeshScene, clearMeshScenes };
}

let dbPromise = null;

function openSharedAssetDb() {
	if (!dbPromise) dbPromise = openAssetDb();
	return dbPromise;
}

const cache = createMeshSceneCache();
export const loadMeshScene = cache.loadMeshScene;
export const subscribeToMeshScene = cache.subscribeToMeshScene;
export const evictMeshScene = cache.evictMeshScene;
export const loadedMeshScene = cache.loadedMeshScene;
