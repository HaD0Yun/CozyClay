// Session cache for imported mesh props.
//
// A stored mesh asset id (`mesh-...`) maps to one parsed three.js scene graph.
// The bytes are decoded once per session and the graph is shared by every user
// of that id; callers clone it before they change it. Loading is async, so
// React components subscribe and re-render when the graph arrives. Until then a
// mesh prop draws as a grey placeholder box of its stored size.
import { BufferAttribute, BufferGeometry, InterleavedBuffer, InterleavedBufferAttribute } from "three";
import { getAsset, isMeshAssetId, isSupportedMeshType, openAssetDb } from "./scene-assets.js";
import { decodeObjText } from "./scene-mesh.js";
import { arrayBufferOf } from "./scene-fbx.js";

// Ship only three's glTF Draco WASM decoder pair (three's DRACOLoader top-level
// URLs otherwise emit a second decoder set and a 719 KB non-WASM fallback).
const DRACO_JS_URL = new URL("../node_modules/three/examples/jsm/libs/draco/gltf/draco_wasm_wrapper.js", import.meta.url).toString();
const DRACO_WASM_URL = new URL("../node_modules/three/examples/jsm/libs/draco/gltf/draco_decoder.wasm", import.meta.url).toString();

function dracoWorkerBody() {
	let ready;
	const dataTypes = (draco) => ({
		Int8Array: draco.DT_INT8, Uint8Array: draco.DT_UINT8, Int16Array: draco.DT_INT16, Uint16Array: draco.DT_UINT16,
		Int32Array: draco.DT_INT32, Uint32Array: draco.DT_UINT32, Float32Array: draco.DT_FLOAT32,
	});
	function decodeGeometry(draco, decoder, array, attributeIDs, attributeTypes) {
		const type = decoder.GetEncodedGeometryType(array);
		const geom = type === draco.TRIANGULAR_MESH ? new draco.Mesh() : type === draco.POINT_CLOUD ? new draco.PointCloud() : null;
		if (!geom) throw new Error("Draco: unexpected geometry type.");
		const status = type === draco.TRIANGULAR_MESH
			? decoder.DecodeArrayToMesh(array, array.byteLength, geom)
			: decoder.DecodeArrayToPointCloud(array, array.byteLength, geom);
		if (!status.ok() || geom.ptr === 0) { draco.destroy(geom); throw new Error("Draco: " + status.error_msg()); }
		const out = { index: null, attributes: [] }, types = dataTypes(draco), count = geom.num_points();
		for (const name in attributeIDs) {
			const attr = decoder.GetAttributeByUniqueId(geom, attributeIDs[name]);
			if (!attr || attr.ptr === 0) continue;
			const typeName = attributeTypes[name], Typed = self[typeName], itemSize = attr.num_components();
			const srcStride = itemSize * Typed.BYTES_PER_ELEMENT, dstByteStride = Math.ceil(srcStride / 4) * 4;
			const dstStride = dstByteStride / Typed.BYTES_PER_ELEMENT, srcBytes = count * srcStride;
			const ptr = draco._malloc(srcBytes);
			decoder.GetAttributeDataArrayForAllPoints(geom, attr, types[typeName], srcBytes, ptr);
			const src = new Typed(draco.HEAPF32.buffer, ptr, srcBytes / Typed.BYTES_PER_ELEMENT);
			let arrayOut;
			if (srcStride === dstByteStride) arrayOut = src.slice();
			else {
				arrayOut = new Typed((count * dstByteStride) / Typed.BYTES_PER_ELEMENT);
				for (let i = 0, o = 0; i < count; i += 1, o += dstStride) for (let j = 0; j < itemSize; j += 1) arrayOut[o + j] = src[i * itemSize + j];
			}
			draco._free(ptr);
			out.attributes.push({ name, array: arrayOut, itemSize, stride: dstStride });
		}
		if (type === draco.TRIANGULAR_MESH) {
			const numIndices = geom.num_faces() * 3, bytes = numIndices * 4, ptr = draco._malloc(bytes);
			decoder.GetTrianglesUInt32Array(geom, bytes, ptr);
			out.index = new Uint32Array(draco.HEAPF32.buffer, ptr, numIndices).slice();
			draco._free(ptr);
		}
		draco.destroy(geom);
		return out;
	}
	self.onmessage = ({ data }) => {
		if (data.type === "init") {
			ready = new Promise((resolve) => { self.DracoDecoderModule({ wasmBinary: data.wasmBinary, onModuleLoaded: (draco) => resolve({ draco }) }); });
			return;
		}
		ready.then(({ draco }) => {
			const decoder = new draco.Decoder();
			try {
				const geometry = decodeGeometry(draco, decoder, new Int8Array(data.buffer), data.attributeIDs, data.attributeTypes);
				const transfers = geometry.attributes.map((a) => a.array.buffer);
				if (geometry.index) transfers.push(geometry.index.buffer);
				self.postMessage({ id: data.id, geometry }, transfers);
			} catch (error) {
				self.postMessage({ id: data.id, error: error?.message || String(error) });
			} finally { draco.destroy(decoder); }
		});
	};
}

function createGltfDracoLoader() {
	let workerPending = null, nextId = 1;
	const pending = new Map();
	function ensureWorker() {
		if (!workerPending) {
			workerPending = Promise.all([
				fetch(DRACO_JS_URL).then((r) => { if (!r.ok) throw new Error(`Draco wrapper HTTP ${r.status}`); return r.text(); }),
				fetch(DRACO_WASM_URL).then((r) => { if (!r.ok) throw new Error(`Draco WASM HTTP ${r.status}`); return r.arrayBuffer(); }),
			]).then(([jsText, wasmBinary]) => {
				const src = dracoWorkerBody.toString();
				const body = `${jsText}\n${src.slice(src.indexOf("{") + 1, src.lastIndexOf("}"))}`;
				const url = URL.createObjectURL(new Blob([body], { type: "text/javascript" }));
				const worker = new Worker(url);
				URL.revokeObjectURL(url);
				worker.onmessage = ({ data }) => {
					const cb = pending.get(data.id);
					if (!cb) return;
					pending.delete(data.id);
					if (data.error) return cb.reject(new Error(data.error));
					const geometry = new BufferGeometry();
					if (data.geometry.index) geometry.setIndex(new BufferAttribute(data.geometry.index, 1));
					for (const { name, array, itemSize, stride } of data.geometry.attributes) {
						geometry.setAttribute(name, stride === itemSize ? new BufferAttribute(array, itemSize) : new InterleavedBufferAttribute(new InterleavedBuffer(array, stride), itemSize, 0));
					}
					cb.resolve(geometry);
				};
				worker.postMessage({ type: "init", wasmBinary }, [wasmBinary]);
				return worker;
			}).catch((error) => { workerPending = null; throw error; });
		}
		return workerPending;
	}
	return {
		preload() { void ensureWorker().catch(() => {}); return this; },
		decodeDracoFile(buffer, onLoad, attributeIDs, attributeTypes, _colorSpace, onError) {
			ensureWorker().then((worker) => new Promise((resolve, reject) => {
				const id = nextId++;
				pending.set(id, { resolve, reject });
				const copy = buffer.slice(0);
				worker.postMessage({ type: "decode", id, buffer: copy, attributeIDs, attributeTypes }, [copy]);
			})).then(onLoad, onError);
		},
	};
}

let loaderPromise;
async function loaders() {
	return (loaderPromise ??= Promise.all([
		import("three/examples/jsm/loaders/GLTFLoader.js"),
		import("three/examples/jsm/libs/meshopt_decoder.module.js"),
		import("three/examples/jsm/loaders/OBJLoader.js"),
		import("three/examples/jsm/loaders/FBXLoader.js"),
	]).then(([{ GLTFLoader }, { MeshoptDecoder }, { OBJLoader }, { FBXLoader }]) => ({
		gltfLoader: new GLTFLoader().setDRACOLoader(createGltfDracoLoader()).setMeshoptDecoder(MeshoptDecoder), OBJLoader, FBXLoader,
	})));
}

/** A mesh scene cache; the options are seams that tests replace. */
export function createMeshSceneCache({
	getRecord = async (id) => getAsset(await openSharedAssetDb(), id),
	parseGlb = async (bytes) => (await loaders()).gltfLoader.parseAsync(arrayBufferOf(bytes), ""),
	parseObj = async (text) => (await loaders()).OBJLoader.parse(text),
	parseFbx = async (bytes) => (await loaders()).FBXLoader.parse(arrayBufferOf(bytes), ""),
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
		notify(entry);
	}

	return { loadMeshScene, subscribeToMeshScene, evictMeshScene };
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
