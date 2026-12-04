import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { proxyFigureBounds } from "../src/character-kind.js";
import { placementAt } from "../src/root-path.js";
import { isProxyFigure } from "../src/scenes.js";

test("proxy bounds follow rendered stature and posture", () => {
	const stand = proxyFigureBounds({ model: "proxy-figure", posture: "stand", x: 2, z: -3 });
	assert.deepEqual(stand.min, { x: 1.78, y: 0, z: -3.22 });
	assert.deepEqual(stand.max, { x: 2.22, y: 1.7, z: -2.78 });

	const sit = proxyFigureBounds({ model: "proxy-figure", posture: "sit", scale: 2 }, { x: -1, y: 0.4, z: 3, rot: 90, scale: 2 });
	assert.equal(sit.min.y, 0.4);
	assert.equal(sit.max.y, 2.6);
	// rot 90 faces +x: the seated legs reach 0.55 * 2 ahead, the back 0.22 * 2 behind.
	assert.ok(Math.abs(sit.min.x + 1.44) < 1e-9 && Math.abs(sit.max.x - 0.1) < 1e-9, JSON.stringify(sit));

	const lie = proxyFigureBounds({ model: "proxy-figure", posture: "lie", x: 4, z: 5, scale: 1.5 }, { x: 4, y: 0.2, z: 5, rot: 0, scale: 1.5 });
	// lie: the pin is the feet (as saved lying figures have always been placed); the body lies on its back from its
	// surface up two body radii, the head's top 1.70 * 1.5 ahead along rot 0 (+z)
	const near = (a, b) => Math.abs(a - b) < 1e-9;
	assert.ok(near(lie.min.y, 0.2) && near(lie.max.y, 0.2 + 0.44 * 1.5), JSON.stringify(lie));
	assert.equal(lie.min.z, 5);
	assert.ok(near(lie.max.z, 7.55), JSON.stringify(lie));
	assert.ok(near(lie.min.x, 4 - 0.33) && near(lie.max.x, 4 + 0.33), JSON.stringify(lie));
	const lieEast = proxyFigureBounds({ model: "proxy-figure", posture: "lie" }, { x: 0, y: 0, z: 0, rot: 90 });
	assert.ok(near(lieEast.max.x, 1.7) && near(lieEast.min.x, 0), `rot 90 lies head toward +x: ${JSON.stringify(lieEast)}`);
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
