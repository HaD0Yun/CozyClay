#!/usr/bin/env node
/**
 * Write tiny ASCII FBX (7.4) cubes for the mesh-import tests.
 *
 * Same standing box as write-cube-obj.mjs and write-cube-glb.mjs: sits on
 * y = 0, centred on XZ. One mesh geometry under one model, Y up, unit scale
 * 1 — no skeleton, no animation, no materials. Importing this module only
 * exports cubeFbx; the fixture files are written when it is run directly.
 */
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const GEOMETRY_ID = 1000001;
const MODEL_ID = 1000002;

function cubeCorners(h) {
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

// Six quads (0-based), wound outward: bottom, top, then the four sides.
const QUADS = [
	[0, 1, 2, 3],
	[4, 7, 6, 5],
	[0, 4, 5, 1],
	[1, 5, 6, 2],
	[2, 6, 7, 3],
	[3, 7, 4, 0],
];

// FBX marks the last index of each polygon as -(index + 1).
function polygonIndices() {
	const out = [];
	for (const quad of QUADS) {
		quad.forEach((index, i) => out.push(i === quad.length - 1 ? -(index + 1) : index));
	}
	return out;
}

function intProperty(name, value) {
	return `\t\tP: "${name}", "int", "Integer", "",${value}`;
}

export function cubeFbx(height) {
	const h = Number(height);
	const vertices = cubeCorners(h).flat();
	const indices = polygonIndices();
	const lines = [
		"; FBX 7.4.0 project file",
		// The loader probes fixed character offsets of the first ~200 bytes to
		// tell ASCII from binary, so this head stays the same for every height.
		"; CozyClay test cube",
		"; ----------------------------------------------------",
		"",
		"FBXHeaderExtension:  {",
		"\tFBXHeaderVersion: 1003",
		"\tFBXVersion: 7400",
		'\tCreator: "CozyClay test fixture"',
		"}",
		"",
		"GlobalSettings:  {",
		"\tVersion: 1000",
		"\tProperties70:  {",
		intProperty("UpAxis", 1),
		intProperty("UpAxisSign", 1),
		intProperty("FrontAxis", 2),
		intProperty("FrontAxisSign", 1),
		intProperty("CoordAxis", 0),
		intProperty("CoordAxisSign", 1),
		'\t\tP: "UnitScaleFactor", "double", "Number", "",1',
		'\t\tP: "OriginalUnitScaleFactor", "double", "Number", "",1',
		"\t}",
		"}",
		"",
		"Documents:  {",
		"\tCount: 1",
		'\tDocument: 1000000, "Scene", "Scene" {',
		"\t\tRootNode: 0",
		"\t}",
		"}",
		"",
		"References:  {",
		"}",
		"",
		"Definitions:  {",
		"\tVersion: 100",
		"\tCount: 3",
		'\tObjectType: "GlobalSettings" {',
		"\t\tCount: 1",
		"\t}",
		'\tObjectType: "Model" {',
		"\t\tCount: 1",
		"\t}",
		'\tObjectType: "Geometry" {',
		"\t\tCount: 1",
		"\t}",
		"}",
		"",
		"Objects:  {",
		`\tGeometry: ${GEOMETRY_ID}, "Geometry::Cube", "Mesh" {`,
		`\t\tVertices: *${vertices.length} {`,
		`\t\t\ta: ${vertices.join(",")}`,
		"\t\t}",
		`\t\tPolygonVertexIndex: *${indices.length} {`,
		`\t\t\ta: ${indices.join(",")}`,
		"\t\t}",
		"\t\tGeometryVersion: 124",
		"\t}",
		`\tModel: ${MODEL_ID}, "Model::Cube", "Mesh" {`,
		"\t\tVersion: 232",
		"\t\tProperties70:  {",
		'\t\t\tP: "Lcl Translation", "Lcl Translation", "", "A",0,0,0',
		'\t\t\tP: "Lcl Rotation", "Lcl Rotation", "", "A",0,0,0',
		'\t\t\tP: "Lcl Scaling", "Lcl Scaling", "", "A",1,1,1',
		"\t\t}",
		"\t\tShading: T",
		'\t\tCulling: "CullingOff"',
		"\t}",
		"}",
		"",
		"Connections:  {",
		"\t;Model::Cube, Model::RootNode",
		`\tC: "OO",${MODEL_ID},0`,
		"\t;Geometry::Cube, Model::Cube",
		`\tC: "OO",${GEOMETRY_ID},${MODEL_ID}`,
		"}",
	];
	return `${lines.join("\n")}\n`;
}

const here = dirname(fileURLToPath(import.meta.url));

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
	mkdirSync(here, { recursive: true });
	const cubes = [
		["unit-cube.fbx", 1],
		["giant-cube.fbx", 50],
		["tiny-cube.fbx", 0.01],
	];
	for (const [name, height] of cubes) {
		const text = cubeFbx(height);
		writeFileSync(join(here, name), text);
		console.log(`wrote ${name} (${Buffer.byteLength(text)} bytes, height ${height} m)`);
	}
}
