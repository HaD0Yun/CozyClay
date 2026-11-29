#!/usr/bin/env node
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const sourceUrl = new URL("../src/mesh-sniff.js", import.meta.url);
const source = readFileSync(sourceUrl, "utf8");
// The MCP process loads this module without the renderer, so it must not pull it in.
assert.doesNotMatch(source, /\bfrom\s*["']three(?:\/[^"']*)?["']/, "mesh-sniff imports nothing from three");
assert.doesNotMatch(source, /\bimport\s*\(?\s*["']three(?:\/[^"']*)?["']/, "mesh-sniff imports nothing from three");

const { classifyMeshBytes, meshMimeForKind } = await import(sourceUrl.href);
const fixture = name => readFileSync(new URL(`./fixtures/${name}`, import.meta.url));

assert.equal(classifyMeshBytes(fixture("unit-cube.glb")), "glb");
assert.equal(classifyMeshBytes(fixture("unit-cube.obj")), "obj");
assert.equal(classifyMeshBytes(fixture("unit-cube.fbx")), "fbx");
assert.equal(classifyMeshBytes(Buffer.from("not a model\n")), null);
assert.equal(classifyMeshBytes(Buffer.from("v 0 1 2\n")), "obj");
assert.equal(classifyMeshBytes(Buffer.from("Kaydara FBX Binary  \0", "latin1")), "fbx");
assert.equal(classifyMeshBytes(Buffer.from("; FBX 6.1.0 project file\nFBXVersion: 6100\n")), "fbx-old");

assert.equal(meshMimeForKind("glb"), "model/gltf-binary");
assert.equal(meshMimeForKind("obj"), "model/obj");
assert.equal(meshMimeForKind("fbx"), "model/fbx");

console.log("PASS verify-mesh-sniff: glTF, OBJ, ASCII FBX, binary FBX and old FBX classify by content");
