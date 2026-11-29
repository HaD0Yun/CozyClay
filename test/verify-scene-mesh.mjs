#!/usr/bin/env node
// Checks GLB mesh-prop import: the magic, the POSITION bounds, the 0.05–10 m fit
// heuristic, drop splitting and the mesh- vs img- id split, on tiny cube
// fixtures that Node can measure without three.js. OBJ and FBX follow.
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

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}

const TOLERANCE = 1e-4;
function near(value, target) {
	return Number.isFinite(value) && Math.abs(value - target) <= TOLERANCE;
}

/** The width, height and depth of a fitted or measured result, or null. */
function fittedBox(result) {
	if (!result) return null;
	const width = result.footprint ? result.footprint.width : result.width;
	const depth = result.footprint ? result.footprint.depth : result.depth;
	const height = result.height;
	if (![width, height, depth].every(Number.isFinite)) return null;
	return { width, height, depth };
}

function fittedIs(result, width, height, depth) {
	const fitted = fittedBox(result);
	return Boolean(fitted) && near(fitted.width, width) && near(fitted.height, height) && near(fitted.depth, depth);
}

function boundsSize(bounds) {
	if (!bounds) return null;
	return {
		width: bounds.max.x - bounds.min.x,
		height: bounds.max.y - bounds.min.y,
		depth: bounds.max.z - bounds.min.z,
	};
}

function fixture(name) {
	return new Uint8Array(readFileSync(new URL(`./fixtures/${name}`, import.meta.url)));
}

const unitGlb = fixture("unit-cube.glb");
const giantGlb = fixture("giant-cube.glb");
const tinyGlb = fixture("tiny-cube.glb");
const unitObj = fixture("unit-cube.obj");
const giantObj = fixture("giant-cube.obj");
const tinyObj = fixture("tiny-cube.obj");
const unitFbx = fixture("unit-cube.fbx");
const giantFbx = fixture("giant-cube.fbx");
const tinyFbx = fixture("tiny-cube.fbx");

function glbFile(bytes, name, type) {
	return new File([bytes], name, { type });
}

function named(name, type) {
	return { name, type };
}

function glbFromJson(json, jsonPad = 0x20) {
	const text = new TextEncoder().encode(JSON.stringify(json));
	const jsonLength = Math.ceil(text.byteLength / 4) * 4;
	const total = 12 + 8 + jsonLength;
	const out = new Uint8Array(total);
	const view = new DataView(out.buffer);
	view.setUint32(0, 0x46546c67, true);
	view.setUint32(4, 2, true);
	view.setUint32(8, total, true);
	view.setUint32(12, jsonLength, true);
	view.setUint32(16, 0x4e4f534a, true);
	out.set(text, 20);
	out.fill(jsonPad, 20 + text.byteLength, total);
	return out;
}

const measurableGlbJson = {
	asset: { version: "2.0" },
	meshes: [{ primitives: [{ attributes: { POSITION: 0 } }] }],
	accessors: [{ min: [0, 0, 0], max: [1, 1, 1], componentType: 5126, count: 8, type: "VEC3" }],
};

function box(minY, maxY, halfXz) {
	return { min: { x: -halfXz, y: minY, z: -halfXz }, max: { x: halfXz, y: maxY, z: halfXz } };
}

async function refuses(name, file, pattern) {
	try {
		await importMeshFile(file, webcrypto.subtle);
		expect(name, false, "resolved instead of throwing");
	} catch (error) {
		expect(name, error instanceof Error && pattern.test(error.message), String(error?.message ?? error));
	}
}

const text = (value) => new TextEncoder().encode(value);

// Magic.
expect("the unit GLB has the glTF magic", isGlbMagic(unitGlb));
expect("the GLB magic is the bytes 'glTF'", unitGlb[0] === 0x67 && unitGlb[1] === 0x6c && unitGlb[2] === 0x54 && unitGlb[3] === 0x46);
expect("PNG bytes are not a GLB", !isGlbMagic(new Uint8Array([0x89, 0x50, 0x4e, 0x47])));
expect("three bytes are not a GLB", !isGlbMagic(new Uint8Array([0x67, 0x6c, 0x54])));
expect("empty bytes are not a GLB", !isGlbMagic(new Uint8Array(0)));

// GLB bounds.
const unitGlbBounds = parseGlbBounds(unitGlb);
const unitGlbSize = boundsSize(unitGlbBounds);
expect(
	"the unit GLB measures 1 m on every side, standing on y = 0",
	Boolean(unitGlbSize) && near(unitGlbSize.height, 1) && near(unitGlbBounds.min.y, 0) && near(unitGlbSize.width, 1) && near(unitGlbSize.depth, 1),
	JSON.stringify(unitGlbBounds),
);
expect("the giant GLB measures 50 m tall (fitting happens only at import)", near(boundsSize(parseGlbBounds(giantGlb))?.height, 50), JSON.stringify(parseGlbBounds(giantGlb)));
expect("the tiny GLB measures 0.01 m tall", near(boundsSize(parseGlbBounds(tinyGlb))?.height, 0.01), JSON.stringify(parseGlbBounds(tinyGlb)));
expect("a GLB header with no chunks has no bounds", parseGlbBounds(new Uint8Array([0x67, 0x6c, 0x54, 0x46, 0, 0, 0, 0])) === null);

// Fit heuristic.
expect("the size constants are 0.05 / 10 / 1 m", MESH_HEIGHT_MIN === 0.05 && MESH_HEIGHT_MAX === 10 && MESH_DEFAULT_HEIGHT === 1);
const kitchen = fitMeshBounds(box(0, 0.9, 0.45));
expect("a 0.9 m prop keeps its size", fittedIs(kitchen, 0.9, 0.9, 0.9), JSON.stringify(kitchen));
const floor = fitMeshBounds(box(0, MESH_HEIGHT_MIN, 0.5));
expect("the 0.05 m floor is inclusive", near(fittedBox(floor)?.height, 0.05), JSON.stringify(floor));
const ceiling = fitMeshBounds({ min: { x: 0, y: 0, z: 0 }, max: { x: 2, y: MESH_HEIGHT_MAX, z: 3 } });
expect("the 10 m ceiling is inclusive", fittedIs(ceiling, 2, 10, 3), JSON.stringify(ceiling));
const huge = fitMeshBounds(box(0, 90, 45));
expect("a 90 m model is fitted to 1 m", fittedIs(huge, 1, 1, 1), JSON.stringify(huge));
const speck = fitMeshBounds(box(0, 0.01, 0.005));
expect("a 0.01 m model is fitted to 1 m", fittedIs(speck, 1, 1, 1), JSON.stringify(speck));
expect(
	"a flat, inverted or NaN box cannot be fitted",
	fitMeshBounds(box(0, 0, 0.5)) === null
		&& fitMeshBounds(box(1, 0.5, 0.5)) === null
		&& fitMeshBounds({ min: { x: 0, y: 0, z: 0 }, max: { x: 1, y: NaN, z: 1 } }) === null,
);

// GLB import.
const unitImport = await importMeshFile(glbFile(unitGlb, "unit-cube.glb", "model/gltf-binary"), webcrypto.subtle);
expect(
	"the unit GLB imports as a 1 m mesh asset",
	isMeshAssetId(unitImport.asset.id)
		&& unitImport.asset.type === "model/gltf-binary"
		&& near(unitImport.height, 1)
		&& near(unitImport.footprint?.width, 1)
		&& near(unitImport.footprint?.depth, 1),
	JSON.stringify({ id: unitImport.asset.id, type: unitImport.asset.type, height: unitImport.height, footprint: unitImport.footprint }),
);
const normalizedGlb = normalizeAsset(unitImport.asset);
expect(
	"the imported GLB asset survives normalizeAsset without a pixel size",
	normalizedGlb?.id === unitImport.asset.id && unitImport.asset.bytes instanceof ArrayBuffer && unitImport.asset.bytes.byteLength > 0,
	JSON.stringify(normalizedGlb && { id: normalizedGlb.id, type: normalizedGlb.type }),
);
const giantImport = await importMeshFile(glbFile(giantGlb, "giant-cube.glb", "model/gltf-binary"), webcrypto.subtle);
const tinyImport = await importMeshFile(glbFile(tinyGlb, "tiny-cube.glb", "model/gltf-binary"), webcrypto.subtle);
expect("giant and tiny GLBs import at 1 m", near(giantImport.height, 1) && near(tinyImport.height, 1), JSON.stringify([giantImport.height, tinyImport.height]));
const cooker = await importMeshFile(glbFile(unitGlb, "cooker.glb", "application/octet-stream"), webcrypto.subtle);
expect(
	"a .glb with an octet-stream type imports and keeps its name",
	isMeshAssetId(cooker.asset.id) && near(cooker.height, 1) && cooker.asset.name === "cooker.glb",
	JSON.stringify({ id: cooker.asset.id, name: cooker.asset.name, height: cooker.height }),
);

const pngBytes = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
await refuses("a PNG is not a 3D model", glbFile(pngBytes, "photo.png", "image/png"), /not a 3D model/i);
await refuses("text named .glb is not a GLB", glbFile(text("hello"), "hello.glb", "model/gltf-binary"), /not a GLB/i);
await refuses("no file is refused", null, /file/i);
await refuses(
	"a model over the source limit is refused before reading",
	{
		name: "huge.glb",
		type: "model/gltf-binary",
		size: 64 * 1024 * 1024,
		arrayBuffer: async () => unitGlb.slice().buffer,
	},
	/too large|larger than 32/i,
);
expect("the source limit is 32 MiB", ASSET_MAX_SOURCE_BYTES === 32 * 1024 * 1024, String(ASSET_MAX_SOURCE_BYTES));

const nulPadded = parseGlbBounds(glbFromJson({ ...measurableGlbJson, extras: { note: "pad" } }, 0));
expect("a JSON chunk padded with NUL bytes still parses", near(boundsSize(nulPadded)?.height, 1), JSON.stringify(nulPadded));

// Compression.
const dracoBytes = glbFromJson({
	...measurableGlbJson,
	extensionsUsed: ["KHR_draco_mesh_compression"],
	meshes: [{ primitives: [{ attributes: { POSITION: 0 }, extensions: { KHR_draco_mesh_compression: { bufferView: 0 } } }] }],
});
expect("Draco is supported by the mesh loader", compressedGlbReason(dracoBytes) === null);
const dracoImported = await importMeshFile(glbFile(dracoBytes, "draco-cube.glb", "model/gltf-binary"));
expect("Draco import retains bytes and measures the declared POSITION box", dracoImported.height === 1 && dracoImported.asset.bytes.byteLength === dracoBytes.byteLength);
const meshoptBytes = glbFromJson({ ...measurableGlbJson, extensionsRequired: ["EXT_meshopt_compression"] });
const meshoptImported = await importMeshFile(glbFile(meshoptBytes, "meshopt-cube.glb", "model/gltf-binary"));
expect("meshopt import retains bytes and measures the declared POSITION box", meshoptImported.height === 1 && meshoptImported.asset.bytes.byteLength === meshoptBytes.byteLength);
const unsupportedBytes = glbFromJson({ ...measurableGlbJson, extensionsRequired: ["KHR_texture_basisu"] });
await refuses(
	"compression without a configured decoder is still refused",
	glbFile(unsupportedBytes, "basis.glb", "model/gltf-binary"),
	/unsupported compression.*KHR_texture_basisu/i,
);
expect("plain GLB and OBJ bytes have no compression reason", compressedGlbReason(unitGlb) === null && compressedGlbReason(unitObj) === null);

// Stored mesh types.
expect(
	"the stored mesh types are GLB, OBJ and FBX in any case",
	isSupportedMeshType("model/gltf-binary")
		&& isSupportedMeshType("MODEL/GLTF-BINARY")
		&& isSupportedMeshType("model/obj")
		&& isSupportedMeshType("model/fbx")
		&& isSupportedMeshType("MODEL/FBX")
		&& !isSupportedMeshType("application/octet-stream")
		&& !isSupportedMeshType("text/plain")
		&& !isSupportedMeshType("image/png"),
);
expect(
	"ASSET_MESH_TYPES lists GLB, OBJ and FBX",
	["model/gltf-binary", "model/obj", "model/fbx"].every((type) => ASSET_MESH_TYPES.includes(type)),
	JSON.stringify(ASSET_MESH_TYPES),
);

// Drops.
const namesOf = (files) => files.map((file) => file.name);
const mixedMeshes = meshFilesFrom({ files: [named("cooker.glb", "model/gltf-binary"), named("a.png", "image/png"), named("notes.pdf", "application/pdf")] });
expect("only the GLB of a mixed drop is a mesh", JSON.stringify(namesOf(mixedMeshes)) === JSON.stringify(["cooker.glb"]), JSON.stringify(namesOf(mixedMeshes)));
const looseGlbs = meshFilesFrom({ files: [named("Stove.GLB", ""), named("pot.glb", "application/octet-stream"), named("pan.glb", "application/gltf-binary")] });
expect("GLBs with an empty, octet-stream or gltf-binary type are meshes", looseGlbs.length === 3, JSON.stringify(namesOf(looseGlbs)));
expect("an empty or missing drop has no meshes", meshFilesFrom({ files: [] }).length === 0 && meshFilesFrom(null).length === 0);

const png = named("a.png", "image/png");
const glb = named("b.glb", "model/gltf-binary");
const pdf = named("c.pdf", "application/pdf");
const split = splitDroppedFiles([png, glb, pdf]);
expect("a drop splits into one image, one mesh, one rejected", split.images.length === 1 && split.meshes.length === 1 && split.rejected.length === 1, JSON.stringify(split));
expect(
	"the GLB is the mesh, never an image — a picture-only drop must not toast it as an unsupported picture",
	split.meshes[0]?.name === "b.glb"
		&& split.images[0]?.name === "a.png"
		&& split.rejected[0]?.name === "c.pdf"
		&& !split.images.some((file) => file.name.endsWith(".glb")),
	JSON.stringify(split),
);
const transferSplit = splitDroppedFiles({ files: [png, glb, pdf] });
expect(
	"a DataTransfer-shaped drop splits the same way",
	transferSplit.images.length === 1 && transferSplit.meshes.length === 1 && transferSplit.rejected.length === 1,
	JSON.stringify(transferSplit),
);

// Ids.
const meshId = await meshIdForBytes(unitGlb, webcrypto.subtle);
const meshIdCopy = await meshIdForBytes(unitGlb.slice(), webcrypto.subtle);
expect("the mesh id depends only on the bytes", meshId === meshIdCopy && isMeshAssetId(meshId), JSON.stringify([meshId, meshIdCopy]));
const imageId = await assetIdForBytes(unitGlb, webcrypto.subtle);
expect(
	"mesh and image ids share the digest but not the prefix",
	meshId.startsWith(MESH_ID_PREFIX)
		&& imageId.startsWith(ASSET_ID_PREFIX)
		&& meshId.slice(MESH_ID_PREFIX.length) === imageId.slice(ASSET_ID_PREFIX.length)
		&& meshId !== imageId,
	JSON.stringify([meshId, imageId]),
);
expect(
	"each id kind is an asset id of its own kind only",
	isAssetId(meshId) && isAssetId(imageId) && !isImageAssetId(meshId) && isMeshAssetId(meshId) && !isMeshAssetId(imageId) && isImageAssetId(imageId),
);
expect(
	"malformed ids are not asset ids",
	!isMeshAssetId("") && !isMeshAssetId("mesh-nope") && !isMeshAssetId(`${MESH_ID_PREFIX}abcdef`) && !isImageAssetId(null) && !isAssetId("mesh-nope"),
);

// OBJ.
expect("the unit OBJ is not GLB magic", !isGlbMagic(unitObj));
expect("the unit OBJ text has v rows", /(^|\n)v\s/.test(new TextDecoder().decode(unitObj)));
const unitObjBounds = parseObjBounds(unitObj);
const unitObjSize = boundsSize(unitObjBounds);
expect(
	"the unit OBJ measures 1 m on every side, standing on y = 0",
	Boolean(unitObjSize) && near(unitObjSize.height, 1) && near(unitObjBounds.min.y, 0) && near(unitObjSize.width, 1) && near(unitObjSize.depth, 1),
	JSON.stringify(unitObjBounds),
);
expect("the giant OBJ measures 50 m tall", near(boundsSize(parseObjBounds(giantObj))?.height, 50), JSON.stringify(parseObjBounds(giantObj)));
expect("the tiny OBJ measures 0.01 m tall", near(boundsSize(parseObjBounds(tinyObj))?.height, 0.01), JSON.stringify(parseObjBounds(tinyObj)));
const bomSize = boundsSize(parseObjBounds(text("﻿v 0 0 0\nv 1 1 1\n")));
expect("a byte-order mark does not hide the first vertex", near(bomSize?.height, 1) && near(bomSize?.width, 1), JSON.stringify(bomSize));
expect("tab-separated v rows count", near(boundsSize(parseObjBounds(text("v\t0\t0\t0\nv\t1\t1\t1\n")))?.height, 1));
const colourSize = boundsSize(parseObjBounds(text("v 0 0 0 1 0 0\nv 1 1 1 0 1 0\n")));
expect("vertex colours after z are ignored", near(colourSize?.width, 1) && near(colourSize?.height, 1), JSON.stringify(colourSize));
expect(
	"normals, faces and material rows are not vertices; empty text has no box",
	parseObjBounds(text("mtllib cube.mtl\nvn 0 1 0\nf 1 2 3\n")) === null && parseObjBounds(text("")) === null,
);

const unitObjImport = await importMeshFile(glbFile(unitObj, "unit-cube.obj", "text/plain"), webcrypto.subtle);
const normalizedObj = normalizeAsset(unitObjImport.asset);
expect(
	"the unit OBJ imports as a 1 m mesh asset",
	isMeshAssetId(unitObjImport.asset.id)
		&& unitObjImport.asset.type === "model/obj"
		&& near(unitObjImport.height, 1)
		&& near(unitObjImport.footprint?.width, 1)
		&& near(unitObjImport.footprint?.depth, 1)
		&& normalizedObj?.id === unitObjImport.asset.id
		&& normalizedObj?.type === "model/obj",
	JSON.stringify({ id: unitObjImport.asset.id, type: unitObjImport.asset.type, height: unitObjImport.height, footprint: unitObjImport.footprint }),
);
const giantObjImport = await importMeshFile(glbFile(giantObj, "giant-cube.obj", ""), webcrypto.subtle);
const tinyObjImport = await importMeshFile(glbFile(tinyObj, "tiny-cube.obj", "application/octet-stream"), webcrypto.subtle);
expect("giant and tiny OBJs import at 1 m", near(giantObjImport.height, 1) && near(tinyObjImport.height, 1), JSON.stringify([giantObjImport.height, tinyObjImport.height]));
const copyObj = await importMeshFile(glbFile(unitObj, "copy.obj", "model/obj"), webcrypto.subtle);
expect("the same OBJ bytes get the same id", copyObj.asset.id === unitObjImport.asset.id, JSON.stringify([copyObj.asset.id, unitObjImport.asset.id]));
const trickObj = await importMeshFile(glbFile(unitGlb, "trick.obj", "text/plain"), webcrypto.subtle);
expect("GLB bytes named .obj import as GLB", trickObj.asset.type === "model/gltf-binary" && near(trickObj.height, 1), JSON.stringify({ type: trickObj.asset.type, height: trickObj.height }));

await refuses("PNG bytes named .obj are not an OBJ", glbFile(pngBytes, "photo.obj", ""), /not an OBJ/i);
await refuses("text without vertices named .obj is not an OBJ", glbFile(text("hello"), "hello.obj", "text/plain"), /not an OBJ/i);
await refuses("text named .glb is still not a GLB", glbFile(text("hello"), "hello.glb", "model/gltf-binary"), /not a GLB/i);
await refuses("unknown bytes are not a 3D model", glbFile(text("????"), "blob.bin", "application/octet-stream"), /not a 3D model/i);

const looseObjs = meshFilesFrom({
	files: [
		named("stove.obj", ""),
		named("pan.obj", "text/plain"),
		named("pot.obj", "application/octet-stream"),
		named("lid.obj", "text/x-obj"),
		named("knob.obj", "application/object"),
	],
});
expect("OBJ files with the loose types are meshes", looseObjs.length === 5, JSON.stringify(namesOf(looseObjs)));
const glbAndObj = meshFilesFrom({ files: [named("stove.glb", "model/gltf-binary"), named("stove.obj", "text/plain")] });
expect("GLB and OBJ files keep drop order", JSON.stringify(namesOf(glbAndObj)) === JSON.stringify(["stove.glb", "stove.obj"]), JSON.stringify(namesOf(glbAndObj)));
const objFile = named("d.obj", "text/plain");
const objSplit = splitDroppedFiles([png, glb, objFile, pdf]);
const objSplitMeshes = namesOf(objSplit.meshes);
expect(
	"an OBJ in a drop is a mesh, never an image",
	objSplit.images.length === 1
		&& objSplit.meshes.length === 2
		&& objSplitMeshes.includes("d.obj")
		&& objSplitMeshes.includes("b.glb")
		&& objSplit.rejected.length === 1
		&& !objSplit.images.some((file) => file.name.endsWith(".obj")),
	JSON.stringify(objSplit),
);
expect(
	"stored OBJ and GLB assets are measured by their type",
	near(boundsSize(meshBoundsFromAsset({ type: "model/obj", bytes: unitObj.buffer }))?.height, 1)
		&& near(boundsSize(meshBoundsFromAsset({ type: "model/gltf-binary", bytes: unitGlb.buffer }))?.height, 1)
		&& meshBoundsFromAsset({ type: "image/png", bytes: unitObj.buffer }) === null,
);

{
	const records = new Map([
		[unitObjImport.asset.id, { id: unitObjImport.asset.id, type: "model/obj", bytes: unitObj.buffer, name: "unit-cube.obj" }],
		[unitImport.asset.id, { id: unitImport.asset.id, type: "model/gltf-binary", bytes: unitGlb.buffer, name: "unit-cube.glb" }],
	]);
	const calls = { glb: 0, obj: 0 };
	const cache = createMeshSceneCache({
		getRecord: async (id) => records.get(id) ?? null,
		parseGlb: async () => {
			calls.glb += 1;
			return { scene: { name: "from-glb" } };
		},
		parseObj: () => {
			calls.obj += 1;
			return { name: "from-obj" };
		},
	});
	const objScene = await cache.loadMeshScene(unitObjImport.asset.id);
	expect("the cache parses an OBJ record with the OBJ parser", calls.obj === 1 && calls.glb === 0 && objScene?.name === "from-obj", JSON.stringify({ calls, scene: objScene }));
	const glbScene = await cache.loadMeshScene(unitImport.asset.id);
	expect("the cache parses a GLB record with the GLB parser and takes its scene", calls.glb === 1 && calls.obj === 1 && glbScene?.name === "from-glb", JSON.stringify({ calls, scene: glbScene }));
}

// FBX.
const fakeBinaryFbx = new Uint8Array([...text("Kaydara FBX Binary  \0"), 0, 0, 0, 0, 0, 0, 0, 0]);
expect(
	"FBX sniffing tells ASCII FBX, binary FBX, GLB and OBJ apart",
	!isGlbMagic(unitFbx)
		&& !isFbxBinaryMagic(unitFbx)
		&& isFbxBinaryMagic(fakeBinaryFbx)
		&& !isFbxBinaryMagic(unitGlb)
		&& readFbxVersion(unitFbx) === 7400
		&& (readFbxVersion(unitObj) === null || readFbxVersion(unitObj) === undefined),
	JSON.stringify({ unit: readFbxVersion(unitFbx), obj: readFbxVersion(unitObj) }),
);
const unitFbxBounds = parseFbxBounds(unitFbx);
const unitFbxSize = boundsSize(unitFbxBounds);
expect(
	"the unit FBX measures 1 m on every side, standing on y = 0",
	Boolean(unitFbxSize) && near(unitFbxSize.height, 1) && near(unitFbxBounds.min.y, 0) && near(unitFbxSize.width, 1) && near(unitFbxSize.depth, 1),
	JSON.stringify(unitFbxBounds),
);
let pngFbxBounds;
try {
	pngFbxBounds = parseFbxBounds(pngBytes);
} catch (error) {
	pngFbxBounds = `threw: ${error?.message ?? error}`;
}
expect(
	"PNG bytes have no FBX bounds and do not throw",
	pngFbxBounds === null && meshBoundsFromAsset({ type: "model/fbx", bytes: pngBytes.buffer }) === null,
	JSON.stringify(pngFbxBounds),
);
expect("the giant FBX measures 50 m tall", near(boundsSize(parseFbxBounds(giantFbx))?.height, 50), JSON.stringify(parseFbxBounds(giantFbx)));
expect("the tiny FBX measures 0.01 m tall", near(boundsSize(parseFbxBounds(tinyFbx))?.height, 0.01), JSON.stringify(parseFbxBounds(tinyFbx)));
const { cubeFbx } = await import("./fixtures/write-cube-fbx.mjs");
const flatFbx = text(cubeFbx(0));
expect("a flat FBX has no bounds", parseFbxBounds(flatFbx) === null, JSON.stringify(parseFbxBounds(flatFbx)));

const unitFbxImport = await importMeshFile(glbFile(unitFbx, "unit-cube.fbx", "text/plain"), webcrypto.subtle);
const normalizedFbx = normalizeAsset(unitFbxImport.asset);
expect(
	"the unit FBX imports as a 1 m mesh asset",
	isMeshAssetId(unitFbxImport.asset.id)
		&& unitFbxImport.asset.type === "model/fbx"
		&& near(unitFbxImport.height, 1)
		&& near(unitFbxImport.footprint?.width, 1)
		&& near(unitFbxImport.footprint?.depth, 1)
		&& normalizedFbx?.id === unitFbxImport.asset.id
		&& normalizedFbx?.type === "model/fbx",
	JSON.stringify({ id: unitFbxImport.asset.id, type: unitFbxImport.asset.type, height: unitFbxImport.height, footprint: unitFbxImport.footprint }),
);
const giantFbxImport = await importMeshFile(glbFile(giantFbx, "giant-cube.fbx", ""), webcrypto.subtle);
const tinyFbxImport = await importMeshFile(glbFile(tinyFbx, "tiny-cube.fbx", "application/octet-stream"), webcrypto.subtle);
expect("giant and tiny FBXs import at 1 m", near(giantFbxImport.height, 1) && near(tinyFbxImport.height, 1), JSON.stringify([giantFbxImport.height, tinyFbxImport.height]));
const copyFbx = await importMeshFile(glbFile(unitFbx, "copy.fbx", "model/fbx"), webcrypto.subtle);
expect("the same FBX bytes get the same id", copyFbx.asset.id === unitFbxImport.asset.id, JSON.stringify([copyFbx.asset.id, unitFbxImport.asset.id]));
const sniffedFbx = await importMeshFile(glbFile(unitFbx, "blob.bin", "application/octet-stream"), webcrypto.subtle);
expect("FBX bytes found by sniffing import as FBX", sniffedFbx.asset.type === "model/fbx" && near(sniffedFbx.height, 1), JSON.stringify({ type: sniffedFbx.asset.type, height: sniffedFbx.height }));
const trickFbx = await importMeshFile(glbFile(unitGlb, "trick.fbx", "text/plain"), webcrypto.subtle);
expect("GLB bytes named .fbx import as GLB", trickFbx.asset.type === "model/gltf-binary" && near(trickFbx.height, 1), JSON.stringify({ type: trickFbx.asset.type, height: trickFbx.height }));

await refuses("PNG bytes named .fbx are not an FBX", glbFile(pngBytes, "photo.fbx", ""), /not an FBX/i);
await refuses("plain text named .fbx is not an FBX", glbFile(text("hello"), "hello.fbx", "text/plain"), /not an FBX/i);
await refuses("OBJ text named .fbx is not an FBX", glbFile(unitObj, "stove.fbx", "text/plain"), /not an FBX/i);
await refuses(
	"an FBX older than 7000 is too old, even with v rows",
	glbFile(text("FBXHeaderExtension:  {\n\tFBXVersion: 6100\n}\nv 0 0 0\nv 1 1 1\n"), "old.fbx", "text/plain"),
	/too old/i,
);
await refuses("a flat FBX has no measurable geometry", glbFile(flatFbx, "flat.fbx", "model/fbx"), /no measurable geometry/i);
await refuses("text named .glb is not a GLB after the FBX checks", glbFile(text("hello"), "hello.glb", "model/gltf-binary"), /not a GLB/i);
expect(
	"OBJ and FBX bytes have no compression reason",
	compressedGlbReason(unitObj) === null && compressedGlbReason(unitFbx) === null && compressedGlbReason(fakeBinaryFbx) === null,
);

const looseFbxs = meshFilesFrom({
	files: [named("stove.fbx", ""), named("pan.fbx", "text/plain"), named("pot.fbx", "application/octet-stream"), named("lid.FBX", "model/fbx")],
});
expect("FBX files with the loose types are meshes", looseFbxs.length === 4, JSON.stringify(namesOf(looseFbxs)));
const allKinds = meshFilesFrom({
	files: [named("stove.glb", "model/gltf-binary"), named("stove.obj", "text/plain"), named("stove.fbx", "text/plain")],
});
expect(
	"GLB, OBJ and FBX files keep drop order",
	JSON.stringify(namesOf(allKinds)) === JSON.stringify(["stove.glb", "stove.obj", "stove.fbx"]),
	JSON.stringify(namesOf(allKinds)),
);
const fbxFile = named("e.fbx", "text/plain");
const fbxSplit = splitDroppedFiles([png, glb, objFile, fbxFile, pdf]);
const fbxSplitMeshes = namesOf(fbxSplit.meshes);
expect(
	"an FBX in a drop is a mesh, never an image",
	fbxSplit.images.length === 1
		&& fbxSplit.meshes.length === 3
		&& fbxSplitMeshes.includes("e.fbx")
		&& fbxSplitMeshes.includes("d.obj")
		&& fbxSplitMeshes.includes("b.glb")
		&& fbxSplit.rejected.length === 1
		&& !fbxSplit.images.some((file) => file.name.endsWith(".fbx")),
	JSON.stringify(fbxSplit),
);
const storedFbxBounds = meshBoundsFromAsset({ type: "model/fbx", bytes: unitFbx.buffer });
expect(
	"a stored FBX asset is measured by its type",
	near(boundsSize(storedFbxBounds)?.height, 1)
		&& near(storedFbxBounds?.min.y, 0)
		&& meshBoundsFromAsset({ type: "image/png", bytes: unitFbx.buffer }) === null,
	JSON.stringify(storedFbxBounds),
);

{
	const records = new Map([
		[unitFbxImport.asset.id, { id: unitFbxImport.asset.id, type: "model/fbx", bytes: unitFbx.buffer, name: "unit-cube.fbx" }],
		[unitObjImport.asset.id, { id: unitObjImport.asset.id, type: "model/obj", bytes: unitObj.buffer, name: "unit-cube.obj" }],
	]);
	const calls = { glb: 0, obj: 0, fbx: 0 };
	const cache = createMeshSceneCache({
		getRecord: async (id) => records.get(id) ?? null,
		parseGlb: async () => {
			calls.glb += 1;
			return { scene: { name: "from-glb" } };
		},
		parseObj: () => {
			calls.obj += 1;
			return { name: "from-obj" };
		},
		parseFbx: () => {
			calls.fbx += 1;
			return { name: "from-fbx" };
		},
	});
	const fbxScene = await cache.loadMeshScene(unitFbxImport.asset.id);
	expect(
		"the cache parses an FBX record with the FBX parser",
		calls.fbx === 1 && calls.glb === 0 && calls.obj === 0 && fbxScene?.name === "from-fbx",
		JSON.stringify({ calls, scene: fbxScene }),
	);
	const objScene = await cache.loadMeshScene(unitObjImport.asset.id);
	expect("the cache still parses an OBJ record with the OBJ parser", calls.obj === 1 && calls.fbx === 1 && objScene?.name === "from-obj", JSON.stringify({ calls, scene: objScene }));
}

if (failures) {
	console.error(`${failures} scene mesh check(s) FAILED`);
	process.exit(1);
}
console.log("all scene mesh checks PASS");
