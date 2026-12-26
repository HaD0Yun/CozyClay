import { muxMP4 } from "./mp4-muxer.js";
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

export function normalizeFrameRange(startFrame, endFrame) {
	if (!Number.isFinite(startFrame) || !Number.isFinite(endFrame)) {
		throw new RangeError("Offscreen export needs an inclusive non-negative range of finite frames");
	}
	const start = Math.round(startFrame);
	const end = Math.round(endFrame);
	if (start < 0 || end < start) {
		throw new RangeError(`Offscreen export needs an inclusive non-negative range, got ${start}..${end}`);
	}
	return { startFrame: start, endFrame: end, frameCount: end - start + 1 };
}

async function pixelHash(pixels, subtle = globalThis.crypto?.subtle) {
	if (!subtle) throw new Error("Web Crypto is unavailable, so pixel hashes cannot be computed");
	const digest = new Uint8Array(await subtle.digest("SHA-256", pixels));
	let hex = "";
	for (const byte of digest) hex += byte.toString(16).padStart(2, "0");
	return hex;
}

// WebGL reads rows bottom-up. Video frames and still images are top-down.
export function flipRows(source, destination, width, height) {
	const stride = width * 4;
	for (let row = 0; row < height; row++) {
		const from = (height - 1 - row) * stride;
		destination.set(source.subarray(from, from + stride), row * stride);
	}
}

function withExportFailureCode(error, code) {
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
function abortable(promise, signal) {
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

async function supportedEncoderConfig(width, height, fps, VideoEncoderClass, signal) {
	if (signal?.aborted) throw abortError();
	const cached = getEncoderConfig(VideoEncoderClass, width, height, fps); if (cached) return cached;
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

function abortError() {
	return new DOMException("The offscreen export was cancelled", "AbortError");
}

/**
 * Address and encode every frame in an inclusive range. `capture(frame, passKind)` must
 * synchronously apply that absolute frame and return the bottom-up RGBA bytes read
 * back from the offscreen WebGL render target. No playback or animation clock is used.
 */
export async function exportOffscreenVideo({
	startFrame,
	endFrame,
	fps,
	width,
	height,
	capture,
	decorate = null,
	signal,
	passKind = null,
	onFrame,
	onPhase,
	VideoEncoderClass = globalThis.VideoEncoder,
	VideoFrameClass = globalThis.VideoFrame,
}) {
	if (signal?.aborted) throw abortError();
	const range = normalizeFrameRange(startFrame, endFrame);
	if (!Number.isFinite(fps) || fps <= 0) throw new RangeError("Offscreen export fps must be positive");
	if (!Number.isInteger(width) || !Number.isInteger(height) || width < 1 || height < 1) throw new RangeError("Offscreen export has invalid dimensions");
	if (typeof capture !== "function") throw new TypeError("Offscreen export capture must be a function");
	if (!VideoEncoderClass || !VideoFrameClass) throw withExportFailureCode(new Error("This browser does not support WebCodecs video export"), "unsupported_codec");

	const config = await supportedEncoderConfig(width, height, fps, VideoEncoderClass, signal); if (signal?.aborted) throw abortError();
	const chunks = [];
	let decoderConfig = null;
	const forgetConfig = () => forgetEncoderConfig(VideoEncoderClass, width, height, fps); const hashes = [];
	let encoderError = null;
	let encoder = null;
	let failureCode = "encode_failed";
	const closeEncoder = () => {
		try {
			if (encoder && encoder.state !== "closed") encoder.close();
		} catch {
			// Cleanup must not replace the original failure or cancellation.
		}
	};
	try {
		encoder = new VideoEncoderClass({
			output(chunk, metadata) {
				try {
					const data = new Uint8Array(chunk.byteLength);
					chunk.copyTo(data);
					chunks.push({
						timestamp: chunk.timestamp,
						duration: chunk.duration ?? Math.round(1_000_000 / fps),
						type: chunk.type,
						data,
					});
					if (!decoderConfig && metadata?.decoderConfig) decoderConfig = metadata.decoderConfig;
				} catch (error) {
					encoderError = error;
				}
			},
			error(error) {
				encoderError = error;
			},
		});
		signal?.addEventListener("abort", closeEncoder, { once: true });
		if (signal?.aborted) throw abortError();
		onPhase?.({ phase: "encoding", cancellable: true });
		if (signal?.aborted) throw abortError();
		const topDown = new Uint8ClampedArray(width * height * 4);
		const frameDurationUs = 1_000_000 / fps;
		const keyInterval = Math.max(1, Math.round(fps * 2));
		try {
			encoder.configure(config);
		} catch (error) {
			// A context loss or a native capability change can invalidate a previously
			// supported config. Probe once again on the next export.
			forgetConfig();
			throw error;
		}
		for (let index = 0; index < range.frameCount; index++) {
			if (signal?.aborted) throw abortError();
			const frame = range.startFrame + index;
			failureCode = "render_failed";
			const pixels = capture(frame, passKind);
			if (!(pixels instanceof Uint8Array) || pixels.byteLength !== topDown.byteLength) {
				throw new Error(`frame ${frame} capture returned ${pixels?.byteLength ?? 0} bytes, expected ${topDown.byteLength}`);
			}
			flipRows(pixels, topDown, width, height);
			const outputPixels = decorate ? decorate(frame, topDown) : topDown;
			if (!(outputPixels instanceof Uint8ClampedArray) || outputPixels.byteLength !== topDown.byteLength) {
				throw new Error(`frame ${frame} decoration returned invalid RGBA bytes`);
			}
			const hash = await abortable(pixelHash(decorate ? outputPixels : pixels), signal);
			hashes.push(hash);
			failureCode = "encode_failed";
			if (signal?.aborted) throw abortError();
			const videoFrame = new VideoFrameClass(outputPixels, {
				format: "RGBA",
				codedWidth: width,
				codedHeight: height,
				timestamp: Math.round(index * frameDurationUs),
				duration: Math.round(frameDurationUs),
			});
			try {
				encoder.encode(videoFrame, { keyFrame: index % keyInterval === 0 });
			} finally {
				videoFrame.close();
			}
			if (encoderError) throw encoderError;
			// Flushes paced by the encoder queue may change the file bytes; determinism covers the addressed pixels and their hashes.
			if (encoder.encodeQueueSize > 4) await abortable(encoder.flush(), signal);
			onFrame?.({ frame, index, frameCount: range.frameCount, hash });
		}
		if (signal?.aborted) throw abortError();
		onPhase?.({ phase: "finalizing", stage: "flush", cancellable: true });
		if (signal?.aborted) throw abortError();
		await abortable(encoder.flush(), signal);
		if (signal?.aborted) throw abortError();
		if (encoderError) throw encoderError;
		encoder.close();

		if (chunks.length !== range.frameCount) {
			throw new Error(`WebCodecs emitted ${chunks.length} frames for ${range.frameCount} inputs`);
		}
		// Mux finalization cannot be interrupted internally; disclose that stage
		// and wait for it to settle before releasing the shared export lock.
		onPhase?.({ phase: "finalizing", stage: "mux", cancellable: false });
		const blob = await muxMP4({
			chunks,
			codec: config.codec,
			decoderConfig: decoderConfig ?? {
				codec: config.codec,
				codedWidth: width,
				codedHeight: height,
			},
			signal,
		});
		if (signal?.aborted) throw abortError();
		return {
			startFrame: range.startFrame,
			endFrame: range.endFrame,
			frameCount: range.frameCount,
			fps,
			width,
			height,
			codec: config.codec,
			mimeType: blob.type,
			encodedFrameCount: chunks.length,
			hashes,
			blob,
		};
	} catch (error) {
		throw withExportFailureCode(error, failureCode);
	} finally {
		signal?.removeEventListener("abort", closeEncoder);
		closeEncoder();
	}
}
