import { Material, ShaderChunk } from "three";

// A scene may write its own text into THREE.ShaderChunk, such as another fog. That table is shared by all that is drawn
// in the page, so what one revision wrote must not reach the next one: every scene starts from the stock texts, and its
// own are back in place whenever it is the one on the stage.
// Taken down when the first scene is built: by then the editor's own texts are in (soft-shadows.js, stage-finish-surface.js).
let stock, key = "";

// Three keeps a compiled shader by the settings it was made with, not by its text.
const { customProgramCacheKey } = Material.prototype;
Material.prototype.customProgramCacheKey = function () { return customProgramCacheKey.call(this) + key; };

export function writtenChunks() {
	stock ??= { ...ShaderChunk };
	const own = Object.keys(ShaderChunk).filter(name => ShaderChunk[name] !== stock[name]);
	return own.length ? Object.fromEntries(own.map(name => [name, ShaderChunk[name]])) : null;
}

export function putChunks(own) {
	const before = writtenChunks();
	if (!before && !own) return;
	for (const name of Object.keys(before ?? {})) if (name in stock) ShaderChunk[name] = stock[name]; else delete ShaderChunk[name];
	Object.assign(ShaderChunk, own);
	key = own ? "chunks:" + JSON.stringify(own) : "";
}
