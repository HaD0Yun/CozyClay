// An agent may send only the body of the scene function. The file gets the whole module, so it runs and reads like any
// other. The names are in scope once here instead of being written out in every scene; the inner block lets a body
// declare one of them for itself.
const HELPERS = ["scene", "group", "mesh", "box", "cyl", "ball", "tube", "surface", "span", "person", "skin", "light", "material", "mat", "sky", "studio", "shadows",
	"rand", "noise", "track", "orbit", "V", "mix", "clamp", "smooth", "geometry", "renderer", "camera", "page"];
// What a scene written as a page of its own reaches for (src/scene-node/scene-page.js).
const PAGE = ["window", "document", "requestAnimationFrame", "cancelAnimationFrame", "innerWidth", "innerHeight", "devicePixelRatio", "addEventListener"];
const MATH = ["PI", "sin", "cos", "tan", "atan", "atan2", "asin", "acos", "abs", "min", "max", "floor", "ceil", "round", "trunc", "sqrt", "cbrt", "pow", "exp", "log", "hypot", "sign"];
const OPEN = "export default ({T," + HELPERS.join(",") + "})=>{const THREE=T,{" + MATH.join(",") + "}=Math,{" + PAGE.join(",") + "}=page;{\n";

// Imports a body starts with. They stay above the wrapper.
const IMPORTS = /^(?:\s*(?:\/\/.*|\/\*[^]*?\*\/|(["'])use strict\1;?|import\b\s*(?:[\w$*{][^"'();]*?from\s*)?(?:"[^"\n]*"|'[^'\n]*')\s*;?))+/;

export function wholeModule(source) {
	if (typeof source !== "string" || /^\s*export\b/m.test(source)) return source;
	const head = IMPORTS.exec(source)?.[0] ?? "", imports = /^\s*import\b/m.test(head) ? head : "";
	return (imports && imports.trim() + "\n") + OPEN + source.slice(imports.length).trim() + "\n}}\n";
}
