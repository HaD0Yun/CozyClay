#!/usr/bin/env node
// Blender-style grid viewport: persistence contract + rendering pins.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import React from "react";
import { transformWithOxc } from "vite";
import {
	STAGE_BACKGROUND,
	GRID_COLORS,
	GRID_COLORS_LIGHT,
	GRID_FOG,
	GRID_VIEW_STORAGE_KEY,
	readStoredGridView,
	writeStoredGridView,
} from "../src/grid-view.js";

// --- constants ------------------------------------------------------------
assert.equal(GRID_VIEW_STORAGE_KEY, "cozyclay.grid-view.v1");
assert.match(STAGE_BACKGROUND, /^#[0-9a-f]{6}$/, "the void is a concrete colour, not a theme lookup");
assert.equal(GRID_FOG.color, STAGE_BACKGROUND, "fog dissolves into the same void, no horizon line");
assert.ok(GRID_FOG.far > GRID_FOG.near && GRID_FOG.near > 0);
for (const key of ["minor", "major", "axisX", "axisZ"]) {
	assert.match(GRID_COLORS[key], /^#[0-9a-f]{6}$/, `${key} line colour is pinned`);
	assert.match(GRID_COLORS_LIGHT[key], /^#[0-9a-f]{6}$/, `${key} light-theme line colour is pinned`);
}
assert.ok(Object.isFrozen(GRID_COLORS) && Object.isFrozen(GRID_FOG));
assert.ok(Object.isFrozen(GRID_COLORS_LIGHT));
assert.notEqual(GRID_COLORS_LIGHT.minor, GRID_COLORS.minor);
assert.notEqual(GRID_COLORS_LIGHT.major, GRID_COLORS.major);

// --- persistence ----------------------------------------------------------
const store = new Map();
const storage = { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, v) };
assert.equal(readStoredGridView(storage), false, "the mode ships off");
writeStoredGridView(storage, true);
assert.equal(store.get(GRID_VIEW_STORAGE_KEY), "1");
assert.equal(readStoredGridView(storage), true);
writeStoredGridView(storage, false);
assert.equal(readStoredGridView(storage), false);
assert.equal(readStoredGridView(storage, true), true, "a scene that asks for the grid shows it, whatever the plain switch says");
writeStoredGridView(storage, false, true);
assert.equal(readStoredGridView(storage, true), false, "until the user turns it off there");
assert.equal(readStoredGridView(null), false, "missing storage is safe");
assert.equal(readStoredGridView(null, true), true);
writeStoredGridView({ setItem() { throw new Error("quota"); } }, true); // must not throw
assert.equal(readStoredGridView({ getItem() { throw new Error("denied"); } }), false);

// --- grid mesh pins (the shader plane, src/grid-floor.jsx) -----------------
const floor = readFileSync(new URL("../src/grid-floor.jsx", import.meta.url), "utf8");
assert.ok(floor.includes("fwidth("), "grid lines are anti-aliased in the fragment shader");
assert.ok(floor.includes("depthWrite: false"), "the transparent grid never writes depth");
assert.ok(floor.includes("fog: false"), "the reference ignores scene fog; it fades itself radially");
assert.ok(floor.includes("mesh.layers.set(layer)"), "the grid can be confined to an editor-only layer");
assert.ok(floor.includes("receiveShadow={false}"), "a reference overlay joins no light transport");
assert.ok(floor.includes("light ? GRID_COLORS_LIGHT : GRID_COLORS") && floor.includes("[colors]"), "switching themes rebuilds the reference grid palette");
assert.ok(floor.includes("useEffect(() => () => material.dispose(), [material])"), "theme switches dispose the previous grid material");

// --- App wiring pins -------------------------------------------------------
const app = ["../src/scene-node/SceneViewport.jsx", "../src/scene-node/use-controls.js", "../src/shell/ViewportToolbar.jsx"].map(path => readFileSync(new URL(path, import.meta.url), "utf8")).join("\n");
assert.ok(
	app.includes('{gridView ? <GridFloor layer={GIZMO_LAYER} light={uiTheme === "light" && studio} /> : floor && <Room studio={studio} light={uiTheme === "light" && studio} />}'),
	"the grid replaces the deck on the export-stripped gizmo layer and shares its theme, sky and HDR overrides included",
);
// Run the same floor expression: which element the shot camera gets for each switch.
const floorStart = app.indexOf("{gridView ? <GridFloor");
const floorLine = app.slice(floorStart, app.indexOf("\n", floorStart)).trim().slice(1, -1);
const compiled = await transformWithOxc(`function render() { return (${floorLine}); }`, "floor.jsx", { lang: "jsx", jsx: { runtime: "classic" } });
const renderFloor = new Function("React", "Room", "GridFloor", "GIZMO_LAYER", "gridView", "floor", "uiTheme", "studio", `${compiled.code}\nreturn render();`);
const Room = () => null, GridFloor = () => null;
const floorOf = (gridView, floorOn) => renderFloor(React, Room, GridFloor, 1, gridView, floorOn, "dark", true);
assert.equal(floorOf(false, true).type, Room, "the shot camera sees the deck when it is on");
assert.equal(floorOf(false, true).props.studio, true, "a stage with no sky of its own stands on the studio deck");
assert.equal(floorOf(false, false), false, "no deck when the floor is off");
const gridFloor = floorOf(true, false);
assert.equal(gridFloor.type, GridFloor, "the grid view draws the reference grid");
assert.equal(gridFloor.props.layer, 1, "the grid stays on the excluded gizmo layer");
const look = readFileSync(new URL("../src/stage-lighting.js", import.meta.url), "utf8");
assert.ok(app.includes("<StageAtmosphere lighting={lighting} keyLight={keyLight} theme={uiTheme} grid={gridView} />")
	&& look.includes("const sky = themed ? stageBackground(theme) : l.sky;"), "the stage follows the UI theme with the grid on or off");
assert.ok(app.includes("writeStoredGridView(preferences, on, gridAsked)"), "the preference persists per browser");
assert.ok(app.includes('ko("Reference grid", "기준 그리드")'), "the View menu offers a bilingual toggle");
assert.ok(
	app.includes('className={"view-menu-item grid-view-switch" + (gridView ? " active" : "")}'),
	"the toggle kept its class and moved into the viewport bar's View menu",
);

console.log("verify-grid-view: all checks passed");
