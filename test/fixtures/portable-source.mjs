import { readFileSync } from "node:fs";

// Same scene ID and colliding root names, different geometry. Probe the actual
// Three object mounted under the Studio transform, including in the browser.
const fixture = readFileSync(new URL("./editor-scene.mjs", import.meta.url), "utf8").replace(/\r?\n/g, "\r\n");
export const original = fixture.replace('ship.name = "ship";', 'ship.name = "ship"; globalThis.__portableShip = ship;');
export const renamed = original.replace('ship.name = "ship";', 'ship.name = "freighter";');
export const unrelated = original.replace("new T.BoxGeometry(12, 2, 3)", "new T.SphereGeometry(3)");
export const projectName = "새 항구 01.cclayproject";
