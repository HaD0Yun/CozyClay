#!/usr/bin/env node
/**
 * Write tiny Wavefront OBJ cubes for the mesh-import tests.
 *
 * Same standing box as write-cube-glb.mjs: sits on y = 0, centred on XZ.
 * There is no `mtllib`: only the geometry file is stored, so the importer
 * falls back to its default material.
 */
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

// Triangles over the corners below, counter-clockwise seen from outside.
const TRIANGLES = [
	[0, 1, 2], [0, 2, 3], // bottom (-y)
	[4, 7, 6], [4, 6, 5], // top (+y)
	[0, 4, 5], [0, 5, 1], // back (-z)
	[1, 5, 6], [1, 6, 2], // right (+x)
	[2, 6, 7], [2, 7, 3], // front (+z)
	[3, 7, 4], [3, 4, 0], // left (-x)
];

function cubeObj(height) {
	const h = Number(height);
	const half = h / 2;
	const vertices = [
		[-half, 0, -half],
		[half, 0, -half],
		[half, 0, half],
		[-half, 0, half],
		[-half, h, -half],
		[half, h, -half],
		[half, h, half],
		[-half, h, half],
	];
	const lines = [`# CozyClay test cube, height ${h} m`, "o Cube"];
	for (const [x, y, z] of vertices) lines.push(`v ${x} ${y} ${z}`);
	for (const [a, b, c] of TRIANGLES) lines.push(`f ${a + 1} ${b + 1} ${c + 1}`);
	return `${lines.join("\n")}\n`;
}

const here = dirname(fileURLToPath(import.meta.url));
mkdirSync(here, { recursive: true });
const cubes = [
	["unit-cube.obj", 1],
	["giant-cube.obj", 50],
	["tiny-cube.obj", 0.01],
];
for (const [name, height] of cubes) {
	const text = cubeObj(height);
	writeFileSync(join(here, name), text);
	console.log(`wrote ${name} (${Buffer.byteLength(text)} bytes, height ${height} m)`);
}
