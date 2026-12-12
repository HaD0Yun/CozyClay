// The MotionBricks fill runs in the scene kernel (native/kernel crate cc-motion, v3/bricks; the kernel method bricks.fill).
// This file is its host on the dev server: the kernel asks for a compile or a network call, the host answers, until
// the fill answers. The compile is the kernel's (motion-v3.js bricksCompile), the network the onnxruntime runner's
// (model.mjs).
import { loadKernelWasm, kernelResult } from "../../src/kernel/kernel-wasm.js";

/** The kernel's feed ({ name: { data, dims, type } }, plain numbers) as the runner's typed arrays. */
const typedFeed = feed => Object.fromEntries(Object.entries(feed).map(([k, { data, dims, type }]) => [k, { data: type === "int32" ? Int32Array.from(data) : Float32Array.from(data), dims, type }]));

/** The compiler skeleton fields the kernel's fill reads. */
export const skeletonOf = sk => ({ model: sk?.model ?? null, index: sk?.index ?? {}, restWorldPos: sk?.restWorldPos ?? [], restWorldRot: sk?.restWorldRot ?? [], landmarks: { sole: sk?.landmarks?.sole ?? {} } });

/**
 * One fill in the kernel. start: { policy: "fill" | "native", spec, skeleton, ...options }; compile: spec -> what a
 * compile answers the fill ({ baked, frames: [{ P, R }], groups }: motion-v3.js bricksCompile); run: async feed -> { out, tokens }. -> the fill's answer, or a thrown Error with the fill's words and code.
 */
export async function kernelFill(start, { compile, run }) {
	const kernel = await loadKernelWasm();
	const call = params => kernelResult(kernel.call({ method: "bricks.fill", params }));
	let step = call({ start });
	try {
		while (step.need) {
			let answer;
			if (step.need.compile) answer = compile(step.need.compile);
			else {
				const t0 = performance.now(), res = await run(typedFeed(step.need.run));
				answer = { out: Array.from(res.out), tokens: res.tokens, ms: performance.now() - t0 };
			}
			step = call({ job: step.job, answer });
		}
	} catch (error) {
		if (step?.job !== undefined) try { call({ job: step.job, cancel: true }); } catch { /* gone */ }
		throw error;
	}
	if (step.thrown) throw Object.assign(new Error(step.thrown.message), step.thrown.code ? { code: step.thrown.code } : {});
	return step.done;
}

/**
 * The fill's data side as plain functions (bricks { op, args }), for the Smart Primitive runner
 * (tools/motionbricks/vault.mjs): somaFK, toCozyPoint, toSomaPoint, somaPose, poseAt, encodePoses, decodeMotion,
 * correctMotion, frameChannels, unwrapSeries, roundChannels, saneChannels, sparseKeys; SOMA_JOINTS, SID and STEP.
 */
export async function bricksKernel() {
	const kernel = await loadKernelWasm();
	const op = name => (...args) => kernelResult(kernel.call({ method: "bricks", params: { op: name, args } }));
	const { joints, step } = op("joints")();
	const fns = Object.fromEntries(["somaFK", "toCozyPoint", "toSomaPoint", "somaPose", "poseAt", "encodePoses", "decodeMotion", "correctMotion", "frameChannels", "unwrapSeries", "roundChannels", "saneChannels", "sparseKeys"].map(n => [n, op(n)]));
	return { ...fns, SOMA_JOINTS: joints, SID: Object.fromEntries(joints.map((n, i) => [n, i])), STEP: step, typedFeed };
}
