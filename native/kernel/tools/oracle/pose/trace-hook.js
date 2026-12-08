// The pose oracle's page hook (a classic script evaluated before any module of the page; see vite.trace.config.mjs).
// globalThis.__poseTrace(module, name, fn, mode) returns a wrapper that counts every call by its traced caller
// ("edges": "<caller key>><callee key>", "-" for none) and, in mode "sample", records calls 1-4, 8, 16, 32, ... of each exported
// function (at most 6 per page): the arguments as they came in, the result, the arguments as the call left them, a
// throw, and the results of the traced calls it made directly ("subs", in order). globalThis.__poseTraceDump() hands
// over the samples, the call counts and the binary table, and starts afresh.
//
// Encoding (one JSON value; decoded by cc-pose's trace.rs):
//   numbers, strings, booleans, null as JSON; undefined {"$":"u"}; NaN, Infinity, -Infinity, -0 {"$":"n","v":"NaN"}
//   arrays as arrays; plain objects as objects (a key "$" in a plain object is written "$$")
//   Vector2/3/4 {"$":"v2"|"v3"|"v4","v":[...]}, Quaternion {"$":"q","v":[x,y,z,w]}, Euler {"$":"e","v":[x,y,z],"o":order}
//   Matrix3/4 {"$":"m3"|"m4","v":[16 column-major]}, Color {"$":"c","v":[r,g,b]}, Box3 {"$":"box3","min","max"}
//   Object3D {"$":"o3","id":k,"type","name","bone":bool,"p":v3,"q":q,"s":v3,"up":v3,"w":m4 (matrixWorld),"ud":userData,
//            "children":[...], mesh fields "geo" and "skel" for a (skinned) mesh} - its parent is not written
//   an object met again in the same value {"$":"ref","id":k}
//   Map {"$":"map","e":[[k,v],...]}, Set {"$":"set","v":[...]}
//   typed array {"$":"bin","t":"Float32Array","n":length,"id":"b<k>"} with its bytes in the dump's binary table (base64)
//   a string over 4,096 characters {"$":"str","n":length,"id":"s<k>"} with its text in the binary table
//   Material {"$":"mat","type",colour and flags}; geometry, texture, render target, renderer, scene {"$":"three","type"}
//   function {"$":"fn","name"}, promise {"$":"promise"}, DOM node or event {"$":"dom","t"}, other class instance
//   {"$":"obj","cls":name, ...own enumerable fields}
//   a value over 50,000 nodes (5,000 for a sub's result) is cut: {"$":"cut"} and the sample says cut
(() => {
	if (globalThis.__poseTrace) return;
	const KEEP = 6, CAP = 50000, SUBCAP = 5000, SUBS = 2000;
	let counts = new Map(), kept = new Map(), samples = [], bins = new Map(), binIds = new WeakMap(), nextBin = 0;
	const stack = [];
	const keepCall = n => n <= 4 || (n & (n - 1)) === 0;
	function bin(a) {
		let id = binIds.get(a);
		if (!id) {
			id = `b${nextBin++}`; binIds.set(a, id);
			const bytes = new Uint8Array(a.buffer, a.byteOffset, a.byteLength);
			let s = ""; for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode.apply(null, bytes.subarray(i, i + 0x8000));
			bins.set(id, { t: a.constructor.name, b64: btoa(s) });
		}
		return { $: "bin", t: a.constructor.name, n: a.length, id };
	}
	let strIds = new Map();
	function str(v) {
		let id = strIds.get(v);
		if (!id) { id = `s${nextBin++}`; strIds.set(v, id); bins.set(id, { t: "string", text: v }); }
		return { $: "str", n: v.length, id };
	}
	function encode(root, cap = CAP) {
		let nodes = 0, cut = false, ids = new Map(), nextId = 0;
		const num = x => Number.isNaN(x) ? { $: "n", v: "NaN" } : x === Infinity ? { $: "n", v: "Infinity" } : x === -Infinity ? { $: "n", v: "-Infinity" } : Object.is(x, -0) ? { $: "n", v: "-0" } : x;
		const arr = a => Array.from(a, num);
		function enc(v, depth) {
			if (++nodes > cap) { cut = true; return { $: "cut" }; }
			if (v === undefined) return { $: "u" };
			if (v === null || typeof v === "boolean") return v;
			if (typeof v === "string") return v.length > 4096 ? str(v) : v;
			if (typeof v === "number") return num(v);
			if (typeof v === "bigint") return { $: "n", v: String(v) };
			if (typeof v === "function") return { $: "fn", name: v.name || "" };
			if (typeof v === "symbol") return { $: "sym", v: String(v.description ?? "") };
			if (ids.has(v)) return { $: "ref", id: ids.get(v) };
			if (depth > 40) { cut = true; return { $: "cut" }; }
			if (ArrayBuffer.isView(v) && !(v instanceof DataView)) return bin(v);
			if (v.isVector3) return { $: "v3", v: arr([v.x, v.y, v.z]) };
			if (v.isVector2) return { $: "v2", v: arr([v.x, v.y]) };
			if (v.isVector4) return { $: "v4", v: arr([v.x, v.y, v.z, v.w]) };
			if (v.isQuaternion) return { $: "q", v: arr([v.x, v.y, v.z, v.w]) };
			if (v.isEuler) return { $: "e", v: arr([v.x, v.y, v.z]), o: v.order };
			if (v.isMatrix4) return { $: "m4", v: arr(v.elements) };
			if (v.isMatrix3) return { $: "m3", v: arr(v.elements) };
			if (v.isColor) return { $: "c", v: arr([v.r, v.g, v.b]) };
			if (v.isBox3) return { $: "box3", min: arr(v.min.toArray()), max: arr(v.max.toArray()) };
			if (typeof Node !== "undefined" && v instanceof Node || typeof Event !== "undefined" && v instanceof Event) return { $: "dom", t: v.constructor?.name ?? "" };
			if (typeof v.then === "function") return { $: "promise" };
			if (v.isMaterial) return { $: "mat", type: v.type, color: v.color ? [v.color.r, v.color.g, v.color.b] : null, opacity: v.opacity, transparent: v.transparent, side: v.side, depthWrite: v.depthWrite, depthTest: v.depthTest, visible: v.visible };
			if (v.isBufferGeometry || v.isTexture || v.isWebGLRenderTarget || v.isWebGLRenderer || v.isScene) return { $: "three", type: v.type ?? v.constructor?.name ?? "" };
			const id = nextId++; ids.set(v, id);
			if (v.isObject3D) {
				const o = { $: "o3", id, type: v.type, name: v.name, bone: Boolean(v.isBone), p: enc(v.position, depth + 1), q: enc(v.quaternion, depth + 1), s: enc(v.scale, depth + 1), up: enc(v.up, depth + 1), w: enc(v.matrixWorld, depth + 1), visible: v.visible, layers: v.layers?.mask ?? null, ud: enc(v.userData ?? {}, depth + 1) };
				if (v.isMesh && v.geometry) {
					const g = v.geometry, at = n => g.attributes?.[n] ? { n: g.attributes[n].count, size: g.attributes[n].itemSize, a: enc(g.attributes[n].array, depth + 1) } : null;
					o.geo = { position: at("position"), skinIndex: at("skinIndex"), skinWeight: at("skinWeight"), index: g.index ? enc(g.index.array, depth + 1) : null };
				}
				if (v.isSkinnedMesh && v.skeleton) o.skel = { bindMatrix: enc(v.bindMatrix, depth + 1), bones: v.skeleton.bones.map(b => enc(b, depth + 1)), inverses: v.skeleton.boneInverses.map(m => enc(m, depth + 1)) };
				o.children = v.children.map(c => enc(c, depth + 1));
				return o;
			}
			if (v instanceof Map) return { $: "map", id, e: [...v].map(([k, x]) => [enc(k, depth + 1), enc(x, depth + 1)]) };
			if (v instanceof Set) return { $: "set", id, v: [...v].map(x => enc(x, depth + 1)) };
			if (Array.isArray(v)) return v.map(x => enc(x, depth + 1));
			const proto = Object.getPrototypeOf(v);
			const plain = proto === Object.prototype || proto === null;
			const o = plain ? {} : { $: "obj", cls: v.constructor?.name ?? "", id };
			if (v instanceof Error) { o.message = v.message; o.code = v.code; o.name = v.name; }
			for (const k of Object.keys(v)) { let x; try { x = v[k]; } catch { x = undefined; } o[k === "$" ? "$$" : k] = enc(x, depth + 1); }
			return o;
		}
		const value = enc(root, 0);
		return { value, cut };
	}
	let edges = new Map();
	// The solve log: every call of the functions a handle drag ends in, written small (track ids for chains and
	// joints, numbers and vectors for the rest), in order. The oracle takes it per step ("solves"): what the handles
	// asked the solver for, the measure of the handle logic.
	const LOG = new Set(["motion/ik-drag.js#solveDragTarget", "motion/ik-drag.js#clampDragTarget", "motion/ik.js#solveSwingAngle", "motion/ik.js#solveEffectorSwing",
		"motion/ik.js#solveHipsTranslate", "motion/ik.js#solveHipsTranslateToFloor", "motion/fingers.js#solveFingerGesture", "motion/ik.js#ikPlantFeet", "motion/ik.js#ikSolvePlantedFeet"]);
	let solveLog = [];
	const small = (v, depth = 0) => {
		if (v === null || typeof v !== "object") return typeof v === "function" ? { $: "fn" } : typeof v === "number" && !Number.isFinite(v) ? String(v) : v === undefined ? { $: "u" } : v;
		if (v.isVector3) return [v.x, v.y, v.z];
		if (v.isQuaternion) return [v.x, v.y, v.z, v.w];
		if (v.isObject3D) return { node: v.name };
		if (v instanceof Map) return { $: "map", size: v.size };
		if (v.track?.id) return { track: v.track.id };
		if (Array.isArray(v)) return depth > 1 ? { $: "arr", n: v.length } : v.map(x => small(x, depth + 1));
		if (depth > 1) return { $: "obj" };
		const o = {};
		for (const k of Object.keys(v)) { if (k === "chains" || k === "record" || k === "open") { o[k] = v[k] ? { $: k } : v[k]; continue; } o[k] = small(v[k], depth + 1); }
		return o;
	};
	globalThis.__poseSolveLog = () => { const out = solveLog; solveLog = []; return out; };
	globalThis.__poseTrace = (mod, name, fn, mode = "sample") => {
		if (typeof fn !== "function" || fn.__poseTraced) return fn;
		const key = `${mod}#${name}`;
		const wrapper = function (...args) {
			const n = (counts.get(key) ?? 0) + 1; counts.set(key, n);
			const parent = stack[stack.length - 1];
			const edge = `${parent ? parent.key : "-"}>${key}`;
			edges.set(edge, (edges.get(edge) ?? 0) + 1);
			let rec = null;
			if (mode === "sample" && keepCall(n) && (kept.get(key) ?? 0) < KEEP) {
				kept.set(key, (kept.get(key) ?? 0) + 1);
				const input = encode(args);
				rec = { key, fn: key, call: n, args: input.value, cut: input.cut, subs: [] };
			}
			stack.push(rec ?? { key, none: true });
			const done = (ret, thrown) => {
				if (parent && !parent.none && parent.subs.length < SUBS) {
					const r = thrown ? null : encode(ret, SUBCAP);
					parent.subs.push(thrown ? { fn: key, thrown: { name: thrown.name ?? "", message: String(thrown.message ?? thrown) } } : { fn: key, ret: r.value });
					if (r?.cut) parent.subsCut = true;
				} else if (parent && !parent.none) parent.subsCut = true;
				if (!rec) return;
				if (thrown) rec.thrown = { name: thrown.name ?? "", message: String(thrown.message ?? thrown), code: thrown.code ?? null };
				else { const r = encode(ret); rec.ret = r.value; rec.cut = rec.cut || r.cut; }
				const after = encode(args); rec.after = after.value; rec.cut = rec.cut || after.cut;
				samples.push(rec);
			};
			const logged = LOG.has(key) ? { fn: name, args: args.map(a => small(a)) } : null;
			try {
				const ret = new.target ? Reflect.construct(fn, args, new.target) : fn.apply(this, args);
				stack.pop();
				if (logged) { logged.ret = small(ret); solveLog.push(logged); }
				if (ret && typeof ret.then === "function" && rec) { rec.async = true; ret.then(v => { const r = encode(v); rec.resolved = r.value; }, e => { rec.rejected = { name: e?.name ?? "", message: String(e?.message ?? e) }; }); }
				done(ret, null);
				return ret;
			} catch (error) {
				stack.pop();
				done(undefined, error);
				throw error;
			}
		};
		for (const k of Object.keys(fn)) wrapper[k] = fn[k];
		Object.defineProperty(wrapper, "name", { value: fn.name });
		wrapper.__poseTraced = true;
		wrapper.prototype = fn.prototype;
		return wrapper;
	};
	globalThis.__poseTraceDump = () => {
		const out = { samples, counts: Object.fromEntries(counts), edges: Object.fromEntries(edges), bins: Object.fromEntries(bins) };
		counts = new Map(); edges = new Map(); kept = new Map(); samples = []; bins = new Map(); binIds = new WeakMap(); strIds = new Map();
		return out;
	};
	globalThis.__poseTraceMark = (label) => { stack.length = 0; return label; };
})();
