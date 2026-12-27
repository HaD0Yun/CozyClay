// An agent may send only the body of the scene function. The file gets the whole module, so it runs and reads like any
// other. The names are in scope once here instead of being written out in every scene; the inner block lets a body
// declare one of them for itself.
const HELPERS = ["scene", "group", "mesh", "box", "cyl", "ball", "tube", "surface", "span", "person", "skin", "light", "material", "mat", "sky", "studio", "shadows",
	"rand", "noise", "track", "orbit", "V", "mix", "clamp", "smooth", "geometry", "renderer"];
const MATH = ["PI", "sin", "cos", "tan", "atan", "atan2", "asin", "acos", "abs", "min", "max", "floor", "ceil", "round", "trunc", "sqrt", "cbrt", "pow", "exp", "log", "hypot", "sign"];
const OPEN = "export default ({T," + HELPERS.join(",") + "})=>{const {" + MATH.join(",") + "}=Math;{\n";

export function wholeModule(source) {
	return typeof source !== "string" || /^\s*(?:export|import)\b/m.test(source) ? source : OPEN + source.trim() + "\n}}\n";
}
