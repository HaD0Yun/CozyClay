#!/usr/bin/env node
/**
 * Write tiny binary glTF 2.0 (GLB) cubes for the mesh-import tests.
 *
 * Same standing box as write-cube-obj.mjs: sits on y = 0, centred on XZ.
 * One mesh, one red PBR material named "Cube" (so the "clay" option has a
 * colour to replace), no compression extensions, no external buffers.
 * Only `node:` built-ins; no three.js.
 */
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const GLB_MAGIC = 0x46546c67; // "glTF"
const GLB_VERSION = 2;
const CHUNK_JSON = 0x4e4f534a; // "JSON"
const CHUNK_BIN = 0x004e4942; // "BIN\0"
const FLOAT = 5126;
const UNSIGNED_SHORT = 5123;
const ARRAY_BUFFER = 34962;
const ELEMENT_ARRAY_BUFFER = 34963;

// Triangles over the corners below, counter-clockwise seen from outside.
const TRIANGLES = [
	[0, 1, 2], [0, 2, 3], // bottom (-y)
	[4, 7, 6], [4, 6, 5], // top (+y)
	[0, 4, 5], [0, 5, 1], // back (-z)
	[1, 5, 6], [1, 6, 2], // right (+x)
	[2, 6, 7], [2, 7, 3], // front (+z)
	[3, 7, 4], [3, 4, 0], // left (-x)
];

function cubeVertices(h) {
	const half = h / 2;
	return [
		[-half, 0, -half],
		[half, 0, -half],
		[half, 0, half],
		[-half, 0, half],
		[-half, h, -half],
		[half, h, -half],
		[half, h, half],
		[-half, h, half],
	];
}

function padTo4(length) {
	return (length + 3) & ~3;
}

function cubeGlb(height) {
	const h = Number(height);
	const vertices = cubeVertices(h);
	const indices = TRIANGLES.flat();

	const positionBytes = vertices.length * 3 * 4;
	const indexBytes = indices.length * 2;
	const binLength = positionBytes + indexBytes;
	const bin = Buffer.alloc(padTo4(binLength), 0);
	vertices.flat().forEach((value, i) => bin.writeFloatLE(value, i * 4));
	indices.forEach((value, i) => bin.writeUInt16LE(value, positionBytes + i * 2));

	const half = h / 2;
	const gltf = {
		asset: { version: "2.0", generator: "CozyClay test cube" },
		scene: 0,
		scenes: [{ nodes: [0] }],
		nodes: [{ name: "Cube", mesh: 0 }],
		meshes: [{
			name: "Cube",
			primitives: [{ attributes: { POSITION: 0 }, indices: 1, material: 0 }],
		}],
		materials: [{
			name: "Cube",
			pbrMetallicRoughness: {
				baseColorFactor: [0.8, 0.22, 0.14, 1],
				metallicFactor: 0,
				roughnessFactor: 0.85,
			},
		}],
		accessors: [
			{
				bufferView: 0,
				componentType: FLOAT,
				count: vertices.length,
				type: "VEC3",
				min: [-half, 0, -half],
				max: [half, h, half],
			},
			{
				bufferView: 1,
				componentType: UNSIGNED_SHORT,
				count: indices.length,
				type: "SCALAR",
			},
		],
		bufferViews: [
			{ buffer: 0, byteOffset: 0, byteLength: positionBytes, target: ARRAY_BUFFER },
			{ buffer: 0, byteOffset: positionBytes, byteLength: indexBytes, target: ELEMENT_ARRAY_BUFFER },
		],
		buffers: [{ byteLength: binLength }],
	};

	const jsonText = Buffer.from(JSON.stringify(gltf), "utf8");
	const json = Buffer.alloc(padTo4(jsonText.length), 0x20);
	jsonText.copy(json);

	const total = 12 + 8 + json.length + 8 + bin.length;
	const out = Buffer.alloc(total);
	let offset = 0;
	offset = out.writeUInt32LE(GLB_MAGIC, offset);
	offset = out.writeUInt32LE(GLB_VERSION, offset);
	offset = out.writeUInt32LE(total, offset);
	offset = out.writeUInt32LE(json.length, offset);
	offset = out.writeUInt32LE(CHUNK_JSON, offset);
	offset += json.copy(out, offset);
	offset = out.writeUInt32LE(bin.length, offset);
	offset = out.writeUInt32LE(CHUNK_BIN, offset);
	bin.copy(out, offset);
	return out;
}

const here = dirname(fileURLToPath(import.meta.url));
mkdirSync(here, { recursive: true });
const cubes = [
	["unit-cube.glb", 1],
	["giant-cube.glb", 50],
	["tiny-cube.glb", 0.01],
];
for (const [name, height] of cubes) {
	const bytes = cubeGlb(height);
	writeFileSync(join(here, name), bytes);
	console.log(`wrote ${name} (${bytes.length} bytes, height ${height} m)`);
}
