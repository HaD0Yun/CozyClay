// Module hooks for modes-record.mjs: the page's controls.jsx runs in Node with its React and react-three-fiber
// imports answered by the recorder's stand-ins (one effect run at mount, refs as plain objects, the canvas element
// the recorder's), its analytics import answered by a no-op, and `.jsx` loaded as an ES module (the file has no JSX).
const STAND_INS = {
	react: "export const useRef = (v) => globalThis.__modesReact.useRef(v); export const useEffect = (f, d) => globalThis.__modesReact.useEffect(f, d); export default {};",
	"@react-three/fiber": "export const useThree = (s) => globalThis.__modesReact.useThree(s); export const useFrame = () => {};",
	"./thrash-friction.js": "export const noteCameraGesture = () => {};",
};
export async function resolve(specifier, context, next) {
	if (Object.hasOwn(STAND_INS, specifier)) return { url: `data:text/javascript,${encodeURIComponent(STAND_INS[specifier])}`, shortCircuit: true };
	return next(specifier, context);
}
export async function load(url, context, next) {
	if (url.endsWith(".jsx")) return { ...(await next(url, { ...context, format: "module" })), format: "module" };
	return next(url, context);
}
