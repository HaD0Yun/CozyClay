// The page's video export: the browser's WebCodecs H.264 encoder takes the frames in order (a browser library, so it
// stays here); the MP4 file is written by the kernel (crate cc-gpu mp4.rs through src/kernel/studio-kernel.js).
import { muxMp4 } from "./kernel/studio-kernel.js";

/** Bytes of a WebCodecs BufferSource (an ArrayBuffer or a view of one), or null. */
function bytesOf(source) {
	if (!source) return null;
	if (source instanceof ArrayBuffer) return new Uint8Array(source);
	if (ArrayBuffer.isView(source)) return new Uint8Array(source.buffer, source.byteOffset, source.byteLength);
	return null;
}

/** JS muxMP4's checks before the kernel writes the file: the same refusals, the same words. */
function muxChecked({ chunks, codec, decoderConfig, width, height, signal }) {
	if (!Array.isArray(chunks) || chunks.length < 1) throw new RangeError("MP4 needs at least one encoded frame");
	if (!decoderConfig || typeof decoderConfig !== "object") throw new TypeError("MP4 needs a decoder config");
	if (!codec.startsWith("avc1")) throw new RangeError(`unsupported MP4 video codec: ${codec}`);
	if (!decoderConfig.description) throw new Error("H.264 MP4 needs the encoder's AVC decoder configuration");
	signal?.throwIfAborted?.();
	const bytes = muxMp4({ chunks, codec, description: bytesOf(decoderConfig.description), width: decoderConfig.codedWidth ?? width, height: decoderConfig.codedHeight ?? height });
	return new Blob([bytes], { type: "video/mp4" });
}

const CODECS = Object.freeze([
	Object.freeze({ codec: "avc1.640032", avc: Object.freeze({ format: "avc" }) }),
	Object.freeze({ codec: "avc1.4d0032", avc: Object.freeze({ format: "avc" }) }),
	Object.freeze({ codec: "avc1.420032", avc: Object.freeze({ format: "avc" }) }),
]);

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

export async function pixelHash(pixels, subtle = globalThis.crypto?.subtle) {
	if (!subtle) throw new Error("Web Crypto is unavailable, so pixel hashes cannot be computed");
	const digest = new Uint8Array(await subtle.digest("SHA-256", pixels));
	let hex = "";
	for (const byte of digest) hex += byte.toString(16).padStart(2, "0");
	return hex;
}

// WebGL reads rows bottom-up; video frames are top-down.
function flipRows(source, destination, width, height) {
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

async function supportedEncoderConfig(width, height, fps, VideoEncoderClass, signal) {
	for (const candidate of CODECS) {
		if (signal?.aborted) throw abortError();
		const config = {
			...candidate,
			width,
			height,
			framerate: fps,
			bitrate: Math.max(2_000_000, Math.round(width * height * fps * 0.24)),
			latencyMode: "quality",
		};
		try {
			const support = await abortable(VideoEncoderClass.isConfigSupported(config), signal);
			if (support?.supported === true) return support.config;
		} catch (error) {
			if (error?.name === "AbortError") throw error;
			// Try the next H.264 profile. A browser can expose WebCodecs while a
			// particular hardware/software encoder profile is unavailable.
		}
	}
	if (signal?.aborted) throw abortError();
	throw withExportFailureCode(new Error("This browser has no H.264 WebCodecs encoder for MP4 export"), "unsupported_codec");
}

function abortError() {
	return new DOMException("The offscreen export was cancelled", "AbortError");
}

/**
 * Address and encode every frame in an inclusive range. `capture(frame, passKind)` must
 * apply that absolute frame and return (or resolve to) the bottom-up RGBA bytes read
 * back from the offscreen render target (WebGL's, or the kernel's WebGPU target through
 * src/kernel/bind/export.js). No playback or animation clock is used.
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

	const config = await supportedEncoderConfig(width, height, fps, VideoEncoderClass, signal);
	if (signal?.aborted) throw abortError();
	const chunks = [];
	let decoderConfig = null;
	const hashes = [];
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
		encoder.configure(config);
		for (let index = 0; index < range.frameCount; index++) {
			if (signal?.aborted) throw abortError();
			const frame = range.startFrame + index;
			failureCode = "render_failed";
			// a capture may answer at once (WebGL's read-back) or later (the kernel's WebGPU read-back is asynchronous)
			const pixels = await abortable(capture(frame, passKind), signal);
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
		const blob = muxChecked({
			chunks,
			codec: config.codec,
			decoderConfig: decoderConfig ?? {
				codec: config.codec,
				codedWidth: width,
				codedHeight: height,
			},
			width,
			height,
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
