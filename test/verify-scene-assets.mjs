#!/usr/bin/env node
import { webcrypto } from "node:crypto";
import {
	ASSET_ID_PREFIX,
	ASSET_MAX_DIMENSION,
	ASSET_MESH_TYPES,
	MESH_ID_PREFIX,
	assetAspect,
	assetGraphSignature,
	assetIdForBytes,
	assetUsageCounts,
	deleteAssetWithGraphGuard,
	assetIdFromDigest,
	downscaleTarget,
	imageFilesFrom,
	imageFilesFromClipboard,
	importImageFile,
	isAssetId,
	isImageAssetId,
	isMeshAssetId,
	isSupportedImageType,
	isSupportedMeshType,
	normalizeAsset,
	referencedAssetIds,
	unreachableAssetIds,
} from "../src/scene-assets.js";

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(condition ? `PASS ${name}` : `FAIL ${name} — ${detail}`);
	if (!condition) failures += 1;
}

const subtle = webcrypto.subtle;
const withoutBytes = (value) => JSON.stringify(value ? { ...value, bytes: value.bytes?.byteLength } : value);

/* ------------------------------------------------------------ ids --- */

const bytes = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 1, 2, 3, 4]);
const id = await assetIdForBytes(bytes, subtle);
expect("identical bytes give the same id", (await assetIdForBytes(bytes.slice(), subtle)) === id && isAssetId(id), id);
expect(
	"different bytes give a different id",
	(await assetIdForBytes(new Uint8Array([0x89, 0x50, 0x4e, 0x47, 1, 2, 3, 5]), subtle)) !== id,
);
expect(
	"an id is the prefix and 32 lower-case hex characters",
	id.startsWith(ASSET_ID_PREFIX) && /^[0-9a-f]{32}$/.test(id.slice(ASSET_ID_PREFIX.length)),
	id,
);
expect("a picture id carries the image prefix, not the mesh prefix", id.startsWith(ASSET_ID_PREFIX) && !id.startsWith(MESH_ID_PREFIX), id);
const meshId = `${MESH_ID_PREFIX}${"ab".repeat(16)}`;
expect("a picture id is an image id and not a mesh id", isAssetId(id) && isImageAssetId(id) && !isMeshAssetId(id));
expect("a mesh id is a mesh id and not an image id", isAssetId(meshId) && isMeshAssetId(meshId) && !isImageAssetId(meshId));
expect("an ArrayBuffer and its view hash alike", (await assetIdForBytes(bytes.buffer, subtle)) === id);
expect(
	"a digest is trimmed and lower-cased into an id",
	assetIdFromDigest("  ABCDEF0123456789ABCDEF0123456789ABCDEF  ") === `${ASSET_ID_PREFIX}abcdef0123456789abcdef0123456789`,
);
expect(
	"a short, non-hex or missing digest gives no id",
	assetIdFromDigest("abc") === null && assetIdFromDigest("zzzz0123456789abcdef0123456789ab") === null && assetIdFromDigest(null) === null,
);
expect(
	"malformed ids are not asset ids",
	!isAssetId("") && !isAssetId("img-nope") && !isAssetId(`${ASSET_ID_PREFIX}abcdef`) && !isAssetId(null),
);
try {
	await assetIdForBytes(bytes, { digest: null });
	expect("hashing without SubtleCrypto asks for a secure context", false, "resolved instead of throwing");
} catch (error) {
	expect("hashing without SubtleCrypto asks for a secure context", /secure context/.test(error?.message), error?.message);
}

/* ---------------------------------------------------------- types --- */

expect(
	"supported picture types are accepted in any case",
	isSupportedImageType("image/png") && isSupportedImageType("IMAGE/WEBP") && isSupportedImageType("image/jpeg"),
);
expect(
	"SVG, PDF and empty types are refused",
	!isSupportedImageType("image/svg+xml") && !isSupportedImageType("application/pdf") && !isSupportedImageType(""),
);
expect(
	"stored mesh types are accepted and loose types are refused",
	isSupportedMeshType("model/gltf-binary") &&
		isSupportedMeshType("MODEL/GLTF-BINARY") &&
		isSupportedMeshType("model/obj") &&
		isSupportedMeshType("model/fbx") &&
		isSupportedMeshType("MODEL/FBX") &&
		!isSupportedMeshType("application/octet-stream") &&
		!isSupportedMeshType("text/plain") &&
		ASSET_MESH_TYPES.includes("model/obj") &&
		ASSET_MESH_TYPES.includes("model/fbx"),
);

/* ------------------------------------------------------ downscale --- */

const small = downscaleTarget(800, 600);
expect("a small picture keeps its size", small.width === 800 && small.height === 600 && small.scaled === false, JSON.stringify(small));
const wide = downscaleTarget(7296, 5472);
expect(
	"a large landscape picture fits the longest edge",
	wide.width === ASSET_MAX_DIMENSION && wide.height === 1536 && wide.scaled === true,
	JSON.stringify(wide),
);
const tall = downscaleTarget(3000, 6000);
expect("a large portrait picture fits the longest edge", tall.height === ASSET_MAX_DIMENSION && tall.width === 1024, JSON.stringify(tall));
expect("a thin picture keeps at least one pixel", downscaleTarget(8192, 1).height === 1 && downscaleTarget(4096, 3).height === 2);
expect("a picture with no size has no target", downscaleTarget(0, 100) === null && downscaleTarget(100, NaN) === null);
expect("a picture is never enlarged", downscaleTarget(10, 10, 2048).scaled === false);

/* -------------------------------------------------------- records --- */

const record = { id, type: "image/png", width: 1200, height: 800, bytes: bytes.buffer, name: "sofa.png" };
const asset = normalizeAsset(record);
expect("a valid record survives", asset?.id === id && asset?.width === 1200 && asset?.name === "sofa.png", withoutBytes(asset));
expect("a derived record preserves its storage role", normalizeAsset({ ...record, role: "derived" }).role === "derived");
expect("aspect is width over height", assetAspect(asset) === 1.5 && assetAspect({ width: 0, height: 4 }) === null);
expect(
	"a record without bytes is dropped",
	normalizeAsset({ ...record, bytes: null }) === null && normalizeAsset({ ...record, bytes: new ArrayBuffer(0) }) === null,
);
expect(
	"a record with a bad size is dropped",
	normalizeAsset({ ...record, width: 0 }) === null &&
		normalizeAsset({ ...record, height: -4 }) === null &&
		normalizeAsset({ ...record, width: "wide" }) === null,
);
expect(
	"a record with a bad id or type is dropped",
	normalizeAsset({ ...record, id: "sofa" }) === null && normalizeAsset({ ...record, type: "image/svg+xml" }) === null,
);
expect(
	"non-records are dropped without throwing",
	normalizeAsset(null) === null && normalizeAsset([record]) === null && normalizeAsset("id") === null,
);
expect(
	"a picture record without a width is dropped",
	normalizeAsset({ id, type: "image/png", height: 800, bytes: bytes.buffer, name: "sofa.png" }) === null,
);
const meshRecord = { id: meshId, type: "MODEL/GLTF-BINARY", bytes: bytes.buffer, name: "stove.glb" };
const meshAsset = normalizeAsset(meshRecord);
expect(
	"a mesh record survives with a lower-cased type and the same bytes",
	meshAsset !== null &&
		meshAsset.id === meshId &&
		meshAsset.type === "model/gltf-binary" &&
		meshAsset.name === "stove.glb" &&
		meshAsset.bytes === bytes.buffer,
	withoutBytes(meshAsset),
);
expect(
	"an id prefix and a type that disagree are dropped",
	normalizeAsset({ ...record, id: meshId }) === null &&
		normalizeAsset({ id, type: "model/gltf-binary", bytes: bytes.buffer, name: "stove.glb" }) === null,
);
const objAsset = normalizeAsset({ id: meshId, type: "model/obj", bytes: bytes.buffer, name: "stove.obj" });
expect("an OBJ mesh record survives", objAsset !== null && objAsset.type === "model/obj" && objAsset.id === meshId, withoutBytes(objAsset));
expect(
	"a mesh record typed as plain text is dropped",
	normalizeAsset({ id: meshId, type: "text/plain", bytes: bytes.buffer, name: "stove.obj" }) === null,
);
const fbxAsset = normalizeAsset({ id: meshId, type: "model/fbx", bytes: bytes.buffer, name: "stove.fbx" });
expect("an FBX mesh record survives", fbxAsset !== null && fbxAsset.type === "model/fbx" && fbxAsset.id === meshId, withoutBytes(fbxAsset));
expect(
	"a mesh record typed as an octet stream is dropped",
	normalizeAsset({ id: meshId, type: "application/octet-stream", bytes: bytes.buffer, name: "stove.fbx" }) === null,
);

/* --------------------------------------------------- reachability --- */

const rendered = `${ASSET_ID_PREFIX}${"a".repeat(32)}`;
const orphan = `${ASSET_ID_PREFIX}${"b".repeat(32)}`;
const source = `${ASSET_ID_PREFIX}${"c".repeat(32)}`;
const matte = `${ASSET_ID_PREFIX}${"d".repeat(32)}`;
const secondSceneAsset = `${ASSET_ID_PREFIX}${"e".repeat(32)}`;
const scenes = [
	{
		objects: [
			{ id: "cube", renderer: "cube" },
			{ id: "matted-cutout", renderer: "cutout", assetId: rendered, sourceAssetId: source, matteAssetId: matte },
			{ id: "duplicated-matted-cutout", renderer: "cutout", assetId: rendered, sourceAssetId: source, matteAssetId: matte },
			{ id: "source-only-cutout", renderer: "cutout", assetId: id, sourceAssetId: id, matteAssetId: "" },
		],
	},
	{ objects: [{ id: "second-scene-cutout", renderer: "cutout", assetId: secondSceneAsset, sourceAssetId: secondSceneAsset, matteAssetId: "" }] },
];
const reachable = referencedAssetIds(scenes);
const usage = assetUsageCounts(scenes);
expect(
	"usage counts include every unique asset reference across all scene objects",
	JSON.stringify([...usage.entries()]) === JSON.stringify([
		[rendered, 2],
		[source, 2],
		[matte, 2],
		[id, 1],
		[secondSceneAsset, 1],
	]),
	JSON.stringify([...usage.entries()]),
);
expect("usage counts ignore invalid ids and hostile scene shapes", assetUsageCounts([{ objects: [{ assetId: "not-an-asset", sourceAssetId: source }, null] }, { objects: "no" }]).get(source) === 1 && assetUsageCounts(null).size === 0);
const graphBase = [{ id: "scene-a", objects: [{ id: "cutout-a", renderer: "cutout", assetId: rendered, sourceAssetId: source, matteAssetId: matte }] }];
const graphSameCountDifferentLineage = [{ id: "scene-a", objects: [{ id: "cutout-a", renderer: "cutout", assetId: rendered, sourceAssetId: secondSceneAsset, matteAssetId: matte }] }];
expect("asset graph signature changes when lineage changes at the same usage count", assetGraphSignature(graphBase) !== assetGraphSignature(graphSameCountDifferentLineage));
expect("asset graph signature is deterministic", assetGraphSignature(graphBase) === assetGraphSignature(structuredClone(graphBase)));
let graphSignature = assetGraphSignature(graphBase);
const guardedActions = [];
const guardedDelete = deleteAssetWithGraphGuard({
	expectedGraphSignature: graphSignature,
	deleteRecord: async () => {
		guardedActions.push("delete");
		graphSignature = assetGraphSignature(graphSameCountDifferentLineage);
	},
	restoreRecord: async () => guardedActions.push("restore"),
	readGraphSignature: () => graphSignature,
});
expect("a graph change during delete restores the record", await guardedDelete === false && JSON.stringify(guardedActions) === JSON.stringify(["delete", "restore"]), JSON.stringify(guardedActions));
expect(
	"a matted cutout keeps its rendered picture, source and matte reachable",
	reachable.has(rendered) && reachable.has(source) && reachable.has(matte),
);
expect("a source-only cutout has no phantom references", reachable.has(id) && !reachable.has(""));
expect("duplicated matted cutouts count their shared id trio once", reachable.size === 5);
expect("an asset in a second scene is reachable", reachable.has(secondSceneAsset));
expect(
	"a malformed scene document references nothing",
	referencedAssetIds(null).size === 0 && referencedAssetIds([{ objects: "no" }, null]).size === 0,
);
expect(
	"only truly unreferenced ids are swept",
	JSON.stringify(unreachableAssetIds([id, rendered, source, matte, secondSceneAsset, orphan], scenes)) === JSON.stringify([orphan]),
);
expect(
	"a picture shared by two scenes is never swept",
	unreachableAssetIds([secondSceneAsset], scenes).length === 0 && unreachableAssetIds([rendered], [scenes[0]]).length === 0,
);
expect("junk stored keys are never swept", JSON.stringify(unreachableAssetIds(["junk", orphan], scenes)) === JSON.stringify([orphan]));
const meshScenes = [{ objects: [{ id: "cooker", renderer: "mesh", assetId: meshId }] }];
expect("a mesh object keeps its model reachable", referencedAssetIds(meshScenes).has(meshId));
expect("a mesh object counts as one use of its model", assetUsageCounts(meshScenes).get(meshId) === 1);

/* --------------------------------------------------------- import --- */

const drawn = [];
const MiB = 1024 * 1024;
const fakeFile = (name, type, data, size = data.byteLength) => ({
	name,
	type,
	size,
	arrayBuffer: async () => data.slice().buffer,
});
function stubs(bitmapWidth, bitmapHeight) {
	let closed = false;
	return {
		subtle,
		createBitmap: async () => ({
			width: bitmapWidth,
			height: bitmapHeight,
			close() {
				closed = true;
			},
		}),
		makeCanvas: (width, height) => ({
			getContext: () => ({
				drawImage: (bitmap, x, y, w, h) => drawn.push({ x, y, w, h }),
			}),
			convertToBlob: async ({ type }) => ({
				type,
				arrayBuffer: async () => new Uint8Array([width & 0xff, height & 0xff, 7]).buffer,
			}),
		}),
		wasClosed: () => closed,
	};
}
const png = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 9, 9, 9]);

const smallImport = await importImageFile(fakeFile("sofa.png", "image/png", png), stubs(1200, 800));
expect(
	"a small picture is imported as is",
	smallImport.width === 1200 && smallImport.height === 800 && smallImport.type === "image/png" && smallImport.name === "sofa.png",
	withoutBytes(smallImport),
);
expect("a small import is named by its own bytes", smallImport.id === (await assetIdForBytes(png, subtle)));
expect("a small import draws nothing", drawn.length === 0);
expect("a small import keeps its aspect", assetAspect(smallImport) === 1.5);
const bigStubs = stubs(7296, 5472);
const bigImport = await importImageFile(fakeFile("wall.png", "image/png", png, 12 * MiB), bigStubs);
expect(
	"a large picture is downscaled to the longest edge",
	bigImport.width === ASSET_MAX_DIMENSION && bigImport.height === 1536 && drawn.at(-1)?.w === ASSET_MAX_DIMENSION,
	JSON.stringify({ width: bigImport.width, height: bigImport.height, drawn: drawn.at(-1) }),
);
expect("a resized import is named by its stored bytes", bigImport.id !== smallImport.id);
expect("the decoded bitmap is released", bigStubs.wasClosed());
const jpegImport = await importImageFile(fakeFile("photo.jpg", "image/jpeg", png, 12 * MiB), stubs(6000, 4000));
expect("a resized PNG stays PNG and a resized JPEG stays JPEG", bigImport.type === "image/png" && jpegImport.type === "image/jpeg", jpegImport.type);

async function refuses(name, file, options, pattern) {
	try {
		await importImageFile(file, options);
		expect(name, false, "resolved instead of throwing");
	} catch (error) {
		expect(name, pattern.test(error?.message), error?.message);
	}
}
await refuses("a PDF is refused", fakeFile("notes.pdf", "application/pdf", png), stubs(10, 10), /not an image/);
await refuses("an SVG is refused", fakeFile("logo.svg", "image/svg+xml", png), stubs(10, 10), /not an image/);
await refuses("an oversized source is refused before decoding", fakeFile("huge.png", "image/png", png, 64 * MiB), stubs(10, 10), /larger than 32 MB/);
await refuses("a missing file is refused", null, stubs(10, 10), /File or Blob/);
await refuses(
	"a picture with no size is refused",
	fakeFile("broken.png", "image/png", png),
	{ ...stubs(0, 0), createBitmap: async () => ({ width: 0, height: 0 }) },
	/no usable size/,
);

/* ----------------------------------------------------------- drop --- */

const dropped = (files) => imageFilesFrom({ files });
const named = (name, type) => ({ name, type });
expect(
	"dropped pictures are kept in order",
	JSON.stringify(dropped([named("a.png", "image/png"), named("b.webp", "image/webp")]).map((file) => file.name)) === JSON.stringify(["a.png", "b.webp"]),
);
expect("untyped files are judged by their extension", dropped([named("Sofa.PNG", ""), named("shot.jpeg", "")]).length === 2);
expect(
	"other files and folders are dropped",
	dropped([named("notes.pdf", "application/pdf"), named("logo.svg", "image/svg+xml"), named("Untitled Folder", ""), named("", "")]).length === 0,
);
expect("an empty drop yields nothing", dropped([]).length === 0 && imageFilesFrom(null).length === 0 && imageFilesFrom({}).length === 0);

/* ------------------------------------------------------ clipboard --- */
// "Copy image" in a browser puts BYTES on the clipboard, which is the only way
// a picture from the web can reach the matte: dragging one hands over a
// cross-origin URL whose pixels a canvas may never read back.

const clipboardItem = (type, file) => ({ kind: "file", type, getAsFile: () => file });
const clipPng = new File([new Uint8Array([1, 2, 3])], "image.png", { type: "image/png" });

const pasted = imageFilesFromClipboard({ items: [clipboardItem("image/png", clipPng)] });
expect("a pasted picture is imported", pasted.length === 1, JSON.stringify(pasted.map((f) => f.type)));
expect("the generic clipboard name is replaced", pasted[0].name !== "image.png" && /^pasted-/.test(pasted[0].name), pasted[0].name);
expect("the pasted bytes survive", pasted[0].type === "image/png" && pasted[0].size === 3);

const clipNamed = new File([new Uint8Array([1])], "sofa.png", { type: "image/png" });
expect(
  "a real filename is kept",
  imageFilesFromClipboard({ items: [clipboardItem("image/png", clipNamed)] })[0].name === "sofa.png",
);

expect("pasted text is ignored", imageFilesFromClipboard({ items: [{ kind: "string", type: "text/plain" }] }).length === 0);
expect(
  "an unsupported image type is refused",
  imageFilesFromClipboard({ items: [clipboardItem("image/svg+xml", new File([""], "a.svg", { type: "image/svg+xml" }))] }).length === 0,
);
expect("an empty clipboard yields nothing", imageFilesFromClipboard({}).length === 0);
expect("a clipboard exposing only files still works", imageFilesFromClipboard({ files: [clipPng] }).length === 1);


if (failures) process.exit(1);
console.log("PASS all scene asset checks");
