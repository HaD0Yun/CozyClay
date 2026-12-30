import assert from "node:assert/strict";
import { DataUtils, PerspectiveCamera, ShaderChunk } from "three";
import { createSource } from "../src/scene-node/source.js";
import { surroundings } from "../src/scene-node/surroundings.js";

// The shadow of a module is as soft as it asks, counted in the texels of the box that follows what is seen.
function shadowOf(asked, size) {
	let sun, table;
	const source = createSource(({ THREE: T, scene, group, mesh, shadows }) => {
		table = group("Table");
		mesh(table, new T.BoxGeometry(size, size, size), new T.MeshStandardMaterial());
		sun = new T.DirectionalLight(0xffffff, 2);
		sun.position.set(size, 3 * size, size);
		if (asked) sun.shadow.radius = asked;
		scene.add(sun);
		shadows(sun, table);
		return { shot: () => [0, size, 4 * size, 0, 0, 0] };
	});
	source.scene.add(table); // the editor mounts the objects beside the module's lights
	source.scene.updateMatrixWorld(true);
	const camera = new PerspectiveCamera(40, 16 / 9, 0.1, 100);
	camera.position.set(0, size, 4 * size);
	camera.lookAt(0, 0, 0);
	camera.updateMatrixWorld(true);
	sun.shadow.updateMatrices(sun, camera);
	source.dispose();
	return sun.shadow;
}
const radiusOf = (asked, size) => shadowOf(asked, size).radius;
for (const size of [0.2, 10]) assert.equal(radiusOf(0, size), 4, "soft without being asked, on a table top and in a street");
assert.equal(radiusOf(6, 1), 6);
assert.equal(radiusOf(50, 1), 8, "not so wide that the samples show");
assert.match(ShaderChunk.shadowmap_pars_fragment, /shadow \/= 16\.0/);
// The map covers what is seen of the set, and the bias is no wider than its texels need.
const cup = shadowOf(0, 0.1), street = shadowOf(0, 10);
const width = ({ camera }) => camera.right - camera.left;
assert.ok(width(cup) < 0.5 && width(street) > 10);
assert.ok(Math.abs(cup.normalBias / width(cup) - street.normalBias / width(street)) < 1e-9, "the offset is as many texels wide at every size");

// A floor takes shadows and casts none. A tray on it casts.
const cast = {};
const table = createSource(({ T, group, mesh, box, light }) => {
	cast.floor = box(group("Floor"), [6, 0.1, 6], "#765", 0, -0.05, 0);
	cast.tray = box(group("Tray"), [0.5, 0.01, 0.4], "#a86", 0, 0.005, 0);
	cast.cup = box(group("Cup"), [0.1, 0.1, 0.1], "#eee", 0, 0.06, 0);
	cast.dish = mesh(group("Dish"), new T.TorusGeometry(0.1, 0.02), "#eee", 0, 0.03, 0.12); // hollow, it can shade itself
	light({ from: [3, 5, 4], back: "#ccc" });
	return { shot: () => [0, 0.4, 0.8, 0, 0, 0] };
});
assert.deepEqual(Object.values(cast).map(mesh => [mesh.castShadow, mesh.receiveShadow]), [[false, true], [true, true], [true, true], [true, true]]);
table.dispose();

// The sky follows the sun: warm and dim when it is low, and always exposed the same.
const lit = from => surroundings({ from, size: 0.53, level: 1 }), noon = lit([1, 9, 2]), evening = lit([-8, 0.5, -3]);
assert.ok(noon.power[2] / noon.power[0] > 0.7 && evening.power[2] / evening.power[0] < 0.2);
assert.ok(noon.horizon[2] > noon.horizon[0] && evening.horizon[0] > evening.horizon[2]);
const dim = surroundings({ from: [1, 9, 2], size: 0.53, level: 0.5 });
assert.ok(Math.abs(dim.power[1] / noon.power[1] - 0.5) < 1e-9);
assert.deepEqual(lit([-8, -0.5, -3]).power, [0, 0, 0], "no sunlight from below the horizon");
// An enclosure sends its own paint back, more of it the lighter it is.
const room = back => surroundings({ from: [3, 5, 4], size: 6, level: 1, back });
assert.ok(room("#c44").horizon[0] > 3 * room("#c44").horizon[2]);
const share = ({ horizon, power }) => horizon[1] / power[1];
assert.ok(share(room("#eee")) > 4 * share(room("#444")));
// What the guide says of level: 1 gives the same light at any hour and in any room. A light meter with a white dome reads it.
const bright = [0.2126, 0.7152, 0.0722], seenAs = ({ reflected: { width, height, data } }, weight) => {
	let sum = 0;
	for (let row = 0, at = 0; row < height; row++) for (let i = 0; i < width; i++, at += 4) {
		const up = Math.PI * ((row + 0.5) / height - 0.5), turn = 2 * Math.PI * ((i + 0.5) / width - 0.5);
		sum += bright.reduce((all, part, k) => all + part * DataUtils.fromHalfFloat(data[at + k]), 0) * Math.cos(up) * weight(Math.cos(turn) * Math.cos(up), Math.sin(up), Math.sin(turn) * Math.cos(up));
	}
	return sum * 2 * Math.PI ** 2 / (width * height);
};
const light = seen => bright.reduce((all, part, k) => all + part * seen.power[k], 0) / 2 + seenAs(seen, () => 1 / 4), gray = light(room("#777"));
for (const seen of [noon, evening, lit([-8, -0.5, -3]), room("#222"), room("#eee")]) assert.ok(Math.abs(light(seen) / gray - 1) < 0.05, "level 1 is as bright: " + light(seen) / gray);
// And of back: the side away from the lamp has only what the walls return, next to nothing from dark ones.
const away = back => seenAs(room(back), (x, y, z) => Math.max(0, -(x * 3 + y * 5 + z * 4) / Math.sqrt(50)));
assert.ok(away("#777") > 4 * away("#333") && away("#ccc") > 2 * away("#777"));
console.log("PASS shadows fit the set at every size, and sky, fill and exposure follow from the lamp");
