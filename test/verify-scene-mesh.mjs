#!/usr/bin/env node
// Mesh props in plain Node: format sniffing, bounds read from the bytes, the
// height fit rule, drop sorting, mesh versus image ids, and which parser the
// mesh scene cache picks for a stored type. Every check runs; failures are
// counted and the exit code reports them at the end.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { webcrypto } from "node:crypto";

import {
	ASSET_ID_PREFIX,
	ASSET_MAX_SOURCE_BYTES,
	ASSET_MESH_TYPES,
	MESH_ID_PREFIX,
	assetIdForBytes,
	isAssetId,
	isImageAssetId,
	isMeshAssetId,
	isSupportedMeshType,
	meshIdForBytes,
	normalizeAsset,
} from "../src/scene-assets.js";
import {
	MESH_DEFAULT_HEIGHT,
	MESH_HEIGHT_MAX,
	MESH_HEIGHT_MIN,
	fitMeshBounds,
	importMeshFile,
	isGlbMagic,
	meshFilesFrom,
	parseGlbBounds,
	parseObjBounds,
	meshBoundsFromAsset,
	compressedGlbReason,
	splitDroppedFiles,
	parseFbxBounds,
	isFbxBinaryMagic,
	readFbxVersion,
} from "../src/scene-mesh.js";
import { createMeshSceneCache } from "../src/scene-mesh-cache.js";
import { cubeFbx } from "./fixtures/write-cube-fbx.mjs";

const subtle = webcrypto.subtle;
const EPS = 1e-4;
const MIB = 1024 * 1024;

let failures = 0;
async function check(name, fn) {
	try {
		await fn();
		console.log(`PASS ${name}`);
	} catch (error) {
		failures += 1;
		console.log(`FAIL ${name} - ${error.stack?.split("\n").slice(0, 3).join(" | ") ?? error.message}`);
	}
}

// ---- helpers ----------------------------------------------------------------

function toArrayBuffer(view) {
	return view.buffer.slice(view.byteOffset, view.byteOffset + view.byteLength);
}

function fixture(name) {
	return toArrayBuffer(readFileSync(new URL(`./fixtures/${name}`, import.meta.url)));
}

function textBytes(text) {
	return toArrayBuffer(new TextEncoder().encode(text));
}

function near(actual, expected, label) {
	assert.ok(Math.abs(actual - expected) <= EPS, `${label}: expected ${expected}, got ${actual}`);
}

function sizeOf(bounds) {
	assert.ok(bounds, "bounds expected");
	return {
		width: bounds.max.x - bounds.min.x,
		height: bounds.max.y - bounds.min.y,
		depth: bounds.max.z - bounds.min.z,
	};
}

function assertMeasured(bounds, { width, height, depth }) {
	const size = sizeOf(bounds);
	if (width !== undefined) near(size.width, width, "width");
	if (height !== undefined) near(size.height, height, "height");
	if (depth !== undefined) near(size.depth, depth, "depth");
}

function assertFitted(fitted, { width, height, depth }) {
	assert.ok(fitted, "fit expected");
	near(fitted.footprint?.width ?? fitted.width, width, "width");
	near(fitted.height, height, "height");
	near(fitted.footprint?.depth ?? fitted.depth, depth, "depth");
}

function box(min, max) {
	return { min: { x: min[0], y: min[1], z: min[2] }, max: { x: max[0], y: max[1], z: max[2] } };
}

function fileOf(bytes, name, type = "") {
	return new File([bytes], name, { type });
}

async function rejects(promise, pattern) {
	await assert.rejects(promise, (error) => {
		assert.ok(error instanceof Error, "an Error");
		assert.match(error.message, pattern);
		return true;
	});
}

function assertImported(result, type, height = 1) {
	assert.equal(result.asset.type, type);
	assert.ok(isMeshAssetId(result.asset.id), `mesh id: ${result.asset.id}`);
	near(result.height, height, "height");
}

const PAD = { spaces: 0x20, nul: 0x00 };

// A GLB with one JSON chunk and no binary chunk.
function buildGlb(json, pad = PAD.spaces) {
	const raw = new TextEncoder().encode(JSON.stringify(json));
	const length = Math.ceil(raw.byteLength / 4) * 4;
	const out = new Uint8Array(12 + 8 + length);
	const view = new DataView(out.buffer);
	view.setUint32(0, 0x46546c67, true);
	view.setUint32(4, 2, true);
	view.setUint32(8, out.byteLength, true);
	view.setUint32(12, length, true);
	view.setUint32(16, 0x4e4f534a, true);
	out.fill(pad, 20);
	out.set(raw, 20);
	return out.buffer;
}

function baseGltf(extra = {}, primitiveExtra = {}) {
	return {
		asset: { version: "2.0" },
		accessors: [{ componentType: 5126, count: 8, type: "VEC3", min: [0, 0, 0], max: [1, 1, 1] }],
		meshes: [{ primitives: [{ attributes: { POSITION: 0 }, ...primitiveExtra }] }],
		...extra,
	};
}

const PNG = toArrayBuffer(new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, 0x49, 0x48, 0x44, 0x52]));
const HELLO = textBytes("hello");

const GLB = { unit: fixture("unit-cube.glb"), giant: fixture("giant-cube.glb"), tiny: fixture("tiny-cube.glb") };
const OBJ = { unit: fixture("unit-cube.obj"), giant: fixture("giant-cube.obj"), tiny: fixture("tiny-cube.obj") };
const FBX = { unit: fixture("unit-cube.fbx"), giant: fixture("giant-cube.fbx"), tiny: fixture("tiny-cube.fbx") };
const FLAT_FBX = textBytes(cubeFbx(0));
const FAKE_BINARY_FBX = toArrayBuffer(new Uint8Array([...new TextEncoder().encode("Kaydara FBX Binary  \0"), 0, 0, 0, 0, 0, 0, 0, 0]));

// ---- magic ------------------------------------------------------------------

await check("unit GLB has the GLB magic", () => {
	assert.equal(isGlbMagic(GLB.unit), true);
	assert.deepEqual([...new Uint8Array(GLB.unit, 0, 4)], [0x67, 0x6c, 0x54, 0x46]);
});

await check("PNG, short and empty bytes are not GLB magic", () => {
	assert.equal(isGlbMagic(PNG), false);
	assert.equal(isGlbMagic(textBytes("glT")), false);
	assert.equal(isGlbMagic(new ArrayBuffer(0)), false);
});

// ---- GLB bounds -------------------------------------------------------------

await check("GLB fixtures measure from their declared boxes", () => {
	const unit = parseGlbBounds(GLB.unit);
	assertMeasured(unit, { width: 1, height: 1, depth: 1 });
	near(unit.min.y, 0, "min y");
	assertMeasured(parseGlbBounds(GLB.giant), { height: 50 });
	assertMeasured(parseGlbBounds(GLB.tiny), { height: 0.01 });
});

await check("a GLB header with no chunks gives null", () => {
	const header = new Uint8Array(8);
	header.set(new TextEncoder().encode("glTF"));
	assert.equal(parseGlbBounds(header.buffer), null);
});

await check("a GLB whose JSON is padded with NUL bytes still measures", () => {
	assertMeasured(parseGlbBounds(buildGlb(baseGltf(), PAD.nul)), { height: 1 });
});

// ---- fit rule ---------------------------------------------------------------

await check("fit constants", () => {
	assert.equal(MESH_HEIGHT_MIN, 0.05);
	assert.equal(MESH_HEIGHT_MAX, 10);
	assert.equal(MESH_DEFAULT_HEIGHT, 1);
});

await check("a plausible height keeps file units as metres", () => {
	assertFitted(fitMeshBounds(box([0, 0, 0], [0.9, 0.9, 0.9])), { width: 0.9, height: 0.9, depth: 0.9 });
});

await check("both ends of the kept range are inclusive", () => {
	near(fitMeshBounds(box([0, 0, 0], [0.05, 0.05, 0.05])).height, 0.05, "min end");
	assertFitted(fitMeshBounds(box([0, 0, 0], [2, 10, 3])), { width: 2, height: 10, depth: 3 });
});

await check("huge and tiny boxes fit to the default height", () => {
	assertFitted(fitMeshBounds(box([0, 0, 0], [90, 90, 90])), { width: 1, height: 1, depth: 1 });
	assertFitted(fitMeshBounds(box([0, 0, 0], [0.01, 0.01, 0.01])), { width: 1, height: 1, depth: 1 });
});

await check("flat, inverted and NaN boxes do not fit", () => {
	assert.equal(fitMeshBounds(box([0, 0, 0], [1, 0, 1])), null);
	assert.equal(fitMeshBounds(box([0, 1, 0], [1, 0.5, 1])), null);
	assert.equal(fitMeshBounds(box([0, 0, 0], [1, Number.NaN, 1])), null);
});

// ---- GLB import -------------------------------------------------------------

let glbImport = null;

await check("unit GLB imports as a mesh asset", async () => {
	glbImport = await importMeshFile(fileOf(GLB.unit, "unit-cube.glb", "model/gltf-binary"), subtle);
	assertImported(glbImport, "model/gltf-binary");
	assertFitted({ height: glbImport.height, footprint: glbImport.footprint }, { width: 1, height: 1, depth: 1 });
	assert.equal(normalizeAsset(glbImport.asset)?.id, glbImport.asset.id);
	assert.ok(glbImport.asset.bytes instanceof ArrayBuffer && glbImport.asset.bytes.byteLength > 0);
});

await check("giant and tiny GLBs import at the default height", async () => {
	assertImported(await importMeshFile(fileOf(GLB.giant, "giant.glb", "model/gltf-binary"), subtle), "model/gltf-binary");
	assertImported(await importMeshFile(fileOf(GLB.tiny, "tiny.glb", "model/gltf-binary"), subtle), "model/gltf-binary");
});

await check("a GLB with a generic type imports by its name and keeps it", async () => {
	const result = await importMeshFile(fileOf(GLB.unit, "cooker.glb", "application/octet-stream"), subtle);
	assertImported(result, "model/gltf-binary");
	assert.equal(result.asset.name, "cooker.glb");
});

await check("GLB import refusals", async () => {
	await rejects(importMeshFile(fileOf(PNG, "photo.png", "image/png"), subtle), /not a 3D model/i);
	await rejects(importMeshFile(fileOf(HELLO, "hello.glb", "model/gltf-binary"), subtle), /not a GLB/i);
	await rejects(importMeshFile(null, subtle), /file/i);
	const huge = { name: "huge.glb", type: "model/gltf-binary", size: 64 * MIB, arrayBuffer: async () => GLB.unit };
	await rejects(importMeshFile(huge, subtle), /too large|larger than 32/i);
});

await check("the source size limit is 32 MiB", () => {
	assert.equal(ASSET_MAX_SOURCE_BYTES, 32 * MIB);
});

// ---- compression ------------------------------------------------------------

await check("a Draco GLB has no reason and imports from its declared box", async () => {
	const draco = { KHR_draco_mesh_compression: { bufferView: 0, attributes: { POSITION: 0 } } };
	const bytes = buildGlb(baseGltf({ extensionsUsed: ["KHR_draco_mesh_compression"] }, { extensions: draco }));
	assert.equal(compressedGlbReason(bytes), null);
	const result = await importMeshFile(fileOf(bytes, "draco.glb", "model/gltf-binary"));
	assert.equal(result.height, 1);
	assert.equal(result.asset.bytes.byteLength, bytes.byteLength);
});

await check("a meshopt GLB imports the same way", async () => {
	const names = ["EXT_meshopt_compression"];
	const bytes = buildGlb(baseGltf({ extensionsUsed: names, extensionsRequired: names }));
	assert.equal(compressedGlbReason(bytes), null);
	const result = await importMeshFile(fileOf(bytes, "meshopt.glb", "model/gltf-binary"));
	assert.equal(result.height, 1);
	assert.equal(result.asset.bytes.byteLength, bytes.byteLength);
});

await check("a basisu GLB is refused with the extension named", async () => {
	const names = ["KHR_texture_basisu"];
	const bytes = buildGlb(baseGltf({ extensionsUsed: names, extensionsRequired: names }));
	await rejects(importMeshFile(fileOf(bytes, "basis.glb", "model/gltf-binary"), subtle), /unsupported compression.*KHR_texture_basisu/i);
});

await check("plain GLB and OBJ fixtures have no compression reason", () => {
	assert.equal(compressedGlbReason(GLB.unit), null);
	assert.equal(compressedGlbReason(OBJ.unit), null);
});

// ---- stored mesh types ------------------------------------------------------

await check("stored mesh types", () => {
	for (const type of ["model/gltf-binary", "MODEL/GLTF-BINARY", "model/obj", "Model/OBJ", "model/fbx", "MODEL/FBX"]) {
		assert.equal(isSupportedMeshType(type), true, type);
	}
	for (const type of ["application/octet-stream", "text/plain", "image/png"]) assert.equal(isSupportedMeshType(type), false, type);
	for (const type of ["model/gltf-binary", "model/obj", "model/fbx"]) assert.ok(ASSET_MESH_TYPES.includes(type), type);
});

// ---- drops ------------------------------------------------------------------

const entry = (name, type = "") => ({ name, type });
const names = (files) => files.map((file) => file.name);

await check("a drop keeps only its GLB as a mesh", () => {
	const files = [entry("cooker.glb", "model/gltf-binary"), entry("a.png", "image/png"), entry("notes.pdf", "application/pdf")];
	assert.deepEqual(names(meshFilesFrom({ files })), ["cooker.glb"]);
});

await check("GLBs with empty, generic and GLB types are meshes", () => {
	const files = [entry("Stove.GLB"), entry("pot.glb", "application/octet-stream"), entry("pan.glb", "application/gltf-binary")];
	assert.deepEqual(names(meshFilesFrom({ files })), ["Stove.GLB", "pot.glb", "pan.glb"]);
});

await check("empty and null drops give no meshes", () => {
	assert.deepEqual(meshFilesFrom({ files: [] }), []);
	assert.deepEqual(meshFilesFrom(null), []);
});

await check("splitDroppedFiles sorts pictures, models and the rest", () => {
	const files = [entry("a.png", "image/png"), entry("b.glb", "model/gltf-binary"), entry("c.pdf", "application/pdf")];
	for (const input of [files, { files }]) {
		const split = splitDroppedFiles(input);
		assert.deepEqual(names(split.images), ["a.png"]);
		assert.deepEqual(names(split.meshes), ["b.glb"]);
		assert.deepEqual(names(split.rejected), ["c.pdf"]);
		assert.ok(!split.images.some((file) => file.name.endsWith(".glb")));
	}
});

// ---- ids --------------------------------------------------------------------

await check("mesh ids follow the bytes", async () => {
	const first = await meshIdForBytes(GLB.unit, subtle);
	const second = await meshIdForBytes(GLB.unit.slice(0), subtle);
	assert.equal(first, second);
	assert.ok(isMeshAssetId(first));
});

await check("image and mesh ids of the same bytes share the digest only", async () => {
	const imageId = await assetIdForBytes(GLB.unit, subtle);
	const meshId = await meshIdForBytes(GLB.unit, subtle);
	assert.ok(imageId.startsWith(ASSET_ID_PREFIX));
	assert.ok(meshId.startsWith(MESH_ID_PREFIX));
	assert.equal(imageId.slice(ASSET_ID_PREFIX.length), meshId.slice(MESH_ID_PREFIX.length));
	assert.notEqual(imageId, meshId);
	assert.ok(isAssetId(imageId) && isAssetId(meshId));
	assert.ok(isMeshAssetId(meshId) && !isImageAssetId(meshId));
	assert.ok(isImageAssetId(imageId) && !isMeshAssetId(imageId));
});

await check("malformed ids are refused", () => {
	assert.equal(isMeshAssetId(""), false);
	assert.equal(isMeshAssetId("mesh-nope"), false);
	assert.equal(isMeshAssetId(`${MESH_ID_PREFIX}abcdef`), false);
	assert.equal(isImageAssetId(null), false);
	assert.equal(isAssetId("mesh-nope"), false);
});

// ---- OBJ --------------------------------------------------------------------

await check("the unit OBJ is text with vertex rows", () => {
	assert.equal(isGlbMagic(OBJ.unit), false);
	assert.match(new TextDecoder().decode(OBJ.unit), /^v\s/m);
});

await check("OBJ fixtures measure from their vertex rows", () => {
	const unit = parseObjBounds(OBJ.unit);
	assertMeasured(unit, { width: 1, height: 1, depth: 1 });
	near(unit.min.y, 0, "min y");
	assertMeasured(parseObjBounds(OBJ.giant), { height: 50 });
	assertMeasured(parseObjBounds(OBJ.tiny), { height: 0.01 });
});

await check("OBJ text variants", () => {
	assertMeasured(parseObjBounds(textBytes("﻿v 0 0 0\nv 1 1 1\n")), { width: 1, height: 1 });
	assertMeasured(parseObjBounds(textBytes("v\t0\t0\t0\r\nv\t1\t1\t1\r\n")), { height: 1 });
	assertMeasured(parseObjBounds(textBytes("v 0 0 0 1 0 0\nv 1 1 1 0 1 0\n")), { width: 1, height: 1 });
	assert.equal(parseObjBounds(textBytes("mtllib cube.mtl\nvn 0 1 0\nf 1 2 3\n")), null);
	assert.equal(parseObjBounds(textBytes("")), null);
});

let objImport = null;

await check("unit OBJ imports as a mesh asset", async () => {
	objImport = await importMeshFile(fileOf(OBJ.unit, "unit-cube.obj", "text/plain"), subtle);
	assertImported(objImport, "model/obj");
	assertFitted({ height: objImport.height, footprint: objImport.footprint }, { width: 1, height: 1, depth: 1 });
	const stored = normalizeAsset(objImport.asset);
	assert.equal(stored?.id, objImport.asset.id);
	assert.equal(stored?.type, "model/obj");
});

await check("giant and tiny OBJs import at the default height", async () => {
	assertImported(await importMeshFile(fileOf(OBJ.giant, "giant.obj"), subtle), "model/obj");
	assertImported(await importMeshFile(fileOf(OBJ.tiny, "tiny.obj", "application/octet-stream"), subtle), "model/obj");
});

await check("the same OBJ bytes get the same id under another name", async () => {
	const copy = await importMeshFile(fileOf(OBJ.unit, "copy.obj", "model/obj"), subtle);
	assert.equal(copy.asset.id, objImport?.asset.id);
});

await check("GLB bytes named .obj import as GLB", async () => {
	assertImported(await importMeshFile(fileOf(GLB.unit, "trick.obj", "text/plain"), subtle), "model/gltf-binary");
});

await check("OBJ import refusals", async () => {
	await rejects(importMeshFile(fileOf(PNG, "photo.obj"), subtle), /not an OBJ/i);
	await rejects(importMeshFile(fileOf(HELLO, "hello.obj", "text/plain"), subtle), /not an OBJ/i);
	await rejects(importMeshFile(fileOf(HELLO, "hello.glb"), subtle), /not a GLB/i);
	await rejects(importMeshFile(fileOf(textBytes("????"), "blob.bin", "application/octet-stream"), subtle), /not a 3D model/i);
});

await check("OBJ files of every loose type are meshes, in order", () => {
	const files = [
		entry("stove.obj"),
		entry("pan.obj", "text/plain"),
		entry("pot.obj", "application/octet-stream"),
		entry("lid.obj", "text/x-obj"),
		entry("knob.obj", "application/object"),
	];
	assert.deepEqual(names(meshFilesFrom({ files })), names(files));
	assert.deepEqual(names(meshFilesFrom({ files: [entry("stove.glb"), entry("stove.obj")] })), ["stove.glb", "stove.obj"]);
});

await check("splitDroppedFiles puts OBJ with the models", () => {
	const files = [entry("a.png", "image/png"), entry("b.glb", "model/gltf-binary"), entry("d.obj", "text/plain"), entry("c.pdf", "application/pdf")];
	const split = splitDroppedFiles(files);
	assert.equal(split.images.length, 1);
	assert.equal(split.meshes.length, 2);
	assert.ok(names(split.meshes).includes("d.obj") && names(split.meshes).includes("b.glb"));
	assert.equal(split.rejected.length, 1);
	assert.ok(!split.images.some((file) => file.name.endsWith(".obj")));
});

await check("stored OBJ and GLB records measure by type", () => {
	assertMeasured(meshBoundsFromAsset({ type: "model/obj", bytes: OBJ.unit }), { height: 1 });
	assertMeasured(meshBoundsFromAsset({ type: "model/gltf-binary", bytes: GLB.unit }), { height: 1 });
	assert.equal(meshBoundsFromAsset({ type: "image/png", bytes: GLB.unit }), null);
});

function countingCache(records, withFbx) {
	const calls = { glb: 0, obj: 0, fbx: 0 };
	const options = {
		getRecord: async (id) => records.get(id) ?? null,
		parseGlb: async () => {
			calls.glb += 1;
			return { scene: { name: "from-glb" } };
		},
		parseObj: async () => {
			calls.obj += 1;
			return { name: "from-obj" };
		},
	};
	if (withFbx) {
		options.parseFbx = async () => {
			calls.fbx += 1;
			return { name: "from-fbx" };
		};
	}
	return { cache: createMeshSceneCache(options), calls };
}

await check("the mesh scene cache picks the OBJ and GLB parsers by type", async () => {
	const records = new Map([
		[objImport.asset.id, objImport.asset],
		[glbImport.asset.id, glbImport.asset],
	]);
	const { cache, calls } = countingCache(records, false);
	const objScene = await cache.loadMeshScene(objImport.asset.id);
	assert.equal(objScene?.name, "from-obj");
	assert.deepEqual([calls.glb, calls.obj], [0, 1]);
	const glbScene = await cache.loadMeshScene(glbImport.asset.id);
	assert.equal(glbScene?.name, "from-glb");
	assert.deepEqual([calls.glb, calls.obj], [1, 1]);
});

// ---- FBX --------------------------------------------------------------------

await check("FBX sniffing", () => {
	assert.equal(isGlbMagic(FBX.unit), false);
	assert.equal(isFbxBinaryMagic(FBX.unit), false);
	assert.equal(isFbxBinaryMagic(FAKE_BINARY_FBX), true);
	assert.equal(isFbxBinaryMagic(GLB.unit), false);
	assert.equal(readFbxVersion(FBX.unit), 7400);
	assert.equal(readFbxVersion(OBJ.unit) ?? null, null);
});

await check("FBX fixtures measure through the loader", () => {
	const unit = parseFbxBounds(FBX.unit);
	assertMeasured(unit, { width: 1, height: 1, depth: 1 });
	near(unit.min.y, 0, "min y");
	assertMeasured(parseFbxBounds(FBX.giant), { height: 50 });
	assertMeasured(parseFbxBounds(FBX.tiny), { height: 0.01 });
});

await check("PNG bytes and a flat cube give no FBX bounds", () => {
	assert.equal(parseFbxBounds(PNG), null);
	assert.equal(meshBoundsFromAsset({ type: "model/fbx", bytes: PNG }), null);
	assert.equal(parseFbxBounds(FLAT_FBX), null);
});

let fbxImport = null;

await check("unit FBX imports as a mesh asset", async () => {
	fbxImport = await importMeshFile(fileOf(FBX.unit, "unit-cube.fbx", "text/plain"), subtle);
	assertImported(fbxImport, "model/fbx");
	assertFitted({ height: fbxImport.height, footprint: fbxImport.footprint }, { width: 1, height: 1, depth: 1 });
	const stored = normalizeAsset(fbxImport.asset);
	assert.equal(stored?.id, fbxImport.asset.id);
	assert.equal(stored?.type, "model/fbx");
});

await check("giant and tiny FBXs import at the default height", async () => {
	assertImported(await importMeshFile(fileOf(FBX.giant, "giant.fbx"), subtle), "model/fbx");
	assertImported(await importMeshFile(fileOf(FBX.tiny, "tiny.fbx", "application/octet-stream"), subtle), "model/fbx");
});

await check("the same FBX bytes get the same id under another name", async () => {
	const copy = await importMeshFile(fileOf(FBX.unit, "copy.fbx", "model/fbx"), subtle);
	assert.equal(copy.asset.id, fbxImport?.asset.id);
});

await check("an FBX with an unhelpful name is found by sniffing", async () => {
	assertImported(await importMeshFile(fileOf(FBX.unit, "blob.bin", "application/octet-stream"), subtle), "model/fbx");
});

await check("GLB bytes named .fbx import as GLB", async () => {
	assertImported(await importMeshFile(fileOf(GLB.unit, "trick.fbx", "text/plain"), subtle), "model/gltf-binary");
});

await check("FBX import refusals", async () => {
	await rejects(importMeshFile(fileOf(PNG, "photo.fbx"), subtle), /not an FBX/i);
	await rejects(importMeshFile(fileOf(HELLO, "hello.fbx", "text/plain"), subtle), /not an FBX/i);
	await rejects(importMeshFile(fileOf(OBJ.unit, "stove.fbx"), subtle), /not an FBX/i);
	const old = textBytes("; FBX 6.1.0 project file\nFBXHeaderExtension:  {\n\tFBXVersion: 6100\n}\nv 0 0 0\nv 1 1 1\n");
	await rejects(importMeshFile(fileOf(old, "old.fbx"), subtle), /too old/i);
	await rejects(importMeshFile(fileOf(FLAT_FBX, "flat.fbx", "model/fbx"), subtle), /no measurable geometry/i);
	await rejects(importMeshFile(fileOf(HELLO, "hello.glb"), subtle), /not a GLB/i);
});

await check("OBJ, FBX and binary FBX have no compression reason", () => {
	assert.equal(compressedGlbReason(OBJ.unit), null);
	assert.equal(compressedGlbReason(FBX.unit), null);
	assert.equal(compressedGlbReason(FAKE_BINARY_FBX), null);
});

await check("FBX files of every loose type are meshes, in order", () => {
	const files = [entry("stove.fbx"), entry("pan.fbx", "text/plain"), entry("pot.fbx", "application/octet-stream"), entry("lid.FBX", "model/fbx")];
	assert.deepEqual(names(meshFilesFrom({ files })), names(files));
	const mixed = [entry("stove.glb"), entry("stove.obj"), entry("stove.fbx")];
	assert.deepEqual(names(meshFilesFrom({ files: mixed })), names(mixed));
});

await check("splitDroppedFiles puts FBX with the models", () => {
	const files = [
		entry("a.png", "image/png"),
		entry("b.glb", "model/gltf-binary"),
		entry("d.obj", "text/plain"),
		entry("e.fbx", "text/plain"),
		entry("c.pdf", "application/pdf"),
	];
	const split = splitDroppedFiles({ files });
	assert.equal(split.images.length, 1);
	assert.deepEqual(names(split.meshes).sort(), ["b.glb", "d.obj", "e.fbx"]);
	assert.equal(split.rejected.length, 1);
	assert.ok(!split.images.some((file) => file.name.endsWith(".fbx")));
});

await check("a stored FBX record measures by type", () => {
	const bounds = meshBoundsFromAsset({ type: "model/fbx", bytes: FBX.unit });
	assertMeasured(bounds, { height: 1 });
	near(bounds.min.y, 0, "min y");
	assert.equal(meshBoundsFromAsset({ type: "image/png", bytes: FBX.unit }), null);
});

await check("the mesh scene cache picks the FBX parser by type", async () => {
	const records = new Map([
		[objImport.asset.id, objImport.asset],
		[fbxImport.asset.id, fbxImport.asset],
	]);
	const { cache, calls } = countingCache(records, true);
	const fbxScene = await cache.loadMeshScene(fbxImport.asset.id);
	assert.equal(fbxScene?.name, "from-fbx");
	assert.deepEqual([calls.glb, calls.obj, calls.fbx], [0, 0, 1]);
	const objScene = await cache.loadMeshScene(objImport.asset.id);
	assert.equal(objScene?.name, "from-obj");
	assert.equal(calls.obj, 1);
});

if (failures > 0) {
	console.error(`${failures} scene mesh check(s) failed`);
	process.exit(1);
}
console.log("all scene mesh checks PASS");
