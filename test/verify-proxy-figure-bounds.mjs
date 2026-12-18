import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { proxyFigureBounds } from "../src/character-kind.js";
import { placementAt } from "../src/kernel/camera-kernel.js";
import { isProxyFigure } from "../src/scenes.js";

test("box person bounds follow the drawn box, stature and posture", () => {
	const near = (a, b) => Math.abs(a - b) < 1e-9;
	// stand: 0.5 wide, 0.22 deep, 1.7 tall, centred on the pin
	const stand = proxyFigureBounds({ model: "proxy-figure", posture: "stand", x: 2, z: -3 });
	assert.ok(near(stand.min.x, 1.75) && near(stand.max.x, 2.25) && near(stand.min.z, -3.11) && near(stand.max.z, -2.89), JSON.stringify(stand));
	assert.ok(near(stand.min.y, 0) && near(stand.max.y, 1.7), JSON.stringify(stand));

	// sit: 0.9 tall over the seat, the same footprint; rot 90 turns the width onto z
	const sit = proxyFigureBounds({ model: "proxy-figure", posture: "sit", scale: 2 }, { x: -1, y: 0.4, z: 3, rot: 90, scale: 2 });
	assert.ok(near(sit.min.y, 0.4) && near(sit.max.y, 0.4 + 1.8), JSON.stringify(sit));
	assert.ok(near(sit.min.x, -1.22) && near(sit.max.x, -0.78) && near(sit.min.z, 2.5) && near(sit.max.z, 3.5), JSON.stringify(sit));

	// lie: the pin is the feet end; the box lies 0.22 high from its surface, 1.7 * 1.5 ahead along rot 0 (+z)
	const lie = proxyFigureBounds({ model: "proxy-figure", posture: "lie", x: 4, z: 5, scale: 1.5 }, { x: 4, y: 0.2, z: 5, rot: 0, scale: 1.5 });
	assert.ok(near(lie.min.y, 0.2) && near(lie.max.y, 0.2 + 0.22 * 1.5), JSON.stringify(lie));
	assert.ok(near(lie.min.z, 5) && near(lie.max.z, 7.55), JSON.stringify(lie));
	assert.ok(near(lie.min.x, 4 - 0.375) && near(lie.max.x, 4 + 0.375), JSON.stringify(lie));
	const lieEast = proxyFigureBounds({ model: "proxy-figure", posture: "lie" }, { x: 0, y: 0, z: 0, rot: 90 });
	assert.ok(near(lieEast.max.x, 1.7) && near(lieEast.min.x, 0), `rot 90 lies toward +x: ${JSON.stringify(lieEast)}`);

	// the core reaches the box's faces: every point plus its radius stays inside the bounds and touches them
	for (const b of [stand, sit, lie]) {
		for (const [i, p] of b.points.entries()) for (const a of ["x", "y", "z"]) assert.ok(p[a] - b.radii[i] >= b.min[a] - 1e-9 && p[a] + b.radii[i] <= b.max[a] + 1e-9, `${a} ${JSON.stringify(p)}`);
		assert.ok(b.bones.length > 0);
	}
});

// App.jsx's studioBounds proxy branch is evaluated from source so a stale
// placement identifier (a missing import) throws here, not only in a browser.
test("App.jsx studioBounds resolves a proxy figure through placementAt", () => {
	const app = readFileSync(new URL("../src/App.jsx", import.meta.url), "utf8");
	const start = app.indexOf("function studioBounds(");
	const end = app.indexOf("function operateStudio(", start);
	assert.ok(start > 0 && end > start, "studioBounds source slice");
	const figure = { id: "p1", model: "proxy-figure", posture: "stand", x: 2, z: -3 };
	const scope = {
		placementAt, proxyFigureBounds, isProxyFigure,
		readStudioState: () => ({ characters: [figure], targets: new Map(), shots: [] }),
		shotAtFrame: () => null,
		sampleAt: () => ({ subject: null }),
		StudioProtocolError: Error,
	};
	const studioBounds = new Function(...Object.keys(scope), `${app.slice(start, end)}\nreturn studioBounds;`)(...Object.values(scope));
	const bounds = studioBounds({ entity: figure, frame: 0, state: {} });
	assert.deepEqual(bounds, proxyFigureBounds(figure, placementAt(figure, 0, { shotAt: () => null, takeRoot: null })));
});
