import { getEncoderConfig, setEncoderConfig, forgetEncoderConfig } from "./offscreen-encoder-cache.js";
const H264_PROFILES = Object.freeze(["6400", "4d00", "4200"]);
const AVC_FORMAT = Object.freeze({ format: "avc" });
// Level 5.0 (0x32) caps a frame at 22,080 macroblocks (~1440p); 1800p-2160p need 5.1/5.2 (0x33/0x34).
const LEVEL_50_MAX_MB = 22080;

function codecCandidates(width, height) {
	const macroblocks = Math.ceil(width / 16) * Math.ceil(height / 16);
	const levels = macroblocks > LEVEL_50_MAX_MB ? ["33", "34", "3c"] : ["32", "33", "34"];
	return levels.flatMap((level) => H264_PROFILES.map((profile) => ({ codec: `avc1.${profile}${level}`, avc: AVC_FORMAT })));
}
export function withExportFailureCode(error, code) {
	try {
		Object.defineProperty(error, "exportFailureCode", {
			value: error?.name === "AbortError" ? "aborted" : code,
			configurable: true,
		});
	} catch {
		// Preserve the original thrown value even if a foreign/frozen error
		// cannot carry metadata. Classification must not replace the error.
	}
	return error;
}

// Native codec probes/flushes are not guaranteed to settle after cancellation.
// Race them against the signal while observing late rejections and removing
// the listener on every outcome. The encoder itself is closed by its owner.
export function abortable(promise, signal) {
	if (!signal) return promise;
	return new Promise((resolve, reject) => {
		const abort = () => { cleanup(); reject(abortError()); };
		const cleanup = () => signal.removeEventListener("abort", abort);
		if (signal.aborted) abort();
		else signal.addEventListener("abort", abort, { once: true });
		Promise.resolve(promise).then(
			(value) => { cleanup(); resolve(value); },
			(error) => { cleanup(); reject(error); },
		);
	});
}

async function probeEncoder(candidate, width, height, fps, VideoEncoderClass, signal) {
	const config = {
		...candidate, width, height, framerate: fps,
		bitrate: Math.max(2_000_000, Math.round(width * height * fps * 0.24)),
		latencyMode: "quality",
	};
	const support = await abortable(VideoEncoderClass.isConfigSupported(config), signal);
	return support?.supported === true ? support.config : null;
}

export async function supportedEncoderConfig(width, height, fps, VideoEncoderClass, signal) {
	if (signal?.aborted) throw abortError();
	const cached = getEncoderConfig(VideoEncoderClass, width, height, fps);
	if (cached) return cached;
	let lastError = null;
	for (const candidate of codecCandidates(width, height)) {
		if (signal?.aborted) throw abortError();
		try {
			const supported = await probeEncoder(candidate, width, height, fps, VideoEncoderClass, signal);
			if (supported) {
				setEncoderConfig(VideoEncoderClass, width, height, fps, supported);
				return supported;
			}
		} catch (error) {
			if (error?.name === "AbortError") throw error;
			lastError = error;
		}
	}
	if (signal?.aborted) throw abortError();
	if (width > 1280 || height > 720 || fps > 60) {
		for (const profile of ["6400", "4200"]) {
			try {
				if (await probeEncoder({ codec: `avc1.${profile}32`, avc: AVC_FORMAT }, 1280, 720, 24, VideoEncoderClass, signal)) {
					throw withExportFailureCode(new Error(`This browser's H.264 encoder refused ${width}x${height} at ${fps} fps — try a lower export height`), "unsupported_codec");
				}
			} catch (error) {
				if (error?.name === "AbortError" || error?.exportFailureCode === "unsupported_codec") throw error;
			}
		}
	}
	const message = lastError?.message ? `H.264 WebCodecs encoder probe failed: ${lastError.message}` : "This browser has no H.264 WebCodecs encoder for MP4 export";
	throw withExportFailureCode(new Error(message), "unsupported_codec");
}

export function abortError() {
	return new DOMException("The offscreen export was cancelled", "AbortError");
}
