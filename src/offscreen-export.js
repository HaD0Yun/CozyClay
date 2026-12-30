import { muxMP4 } from "./mp4-muxer.js";
import { abortable, abortError, supportedEncoderConfig, withExportFailureCode } from "./offscreen-codec.js";
import { forgetEncoderConfig } from "./offscreen-encoder-cache.js";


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

	const config = await supportedEncoderConfig(width, height, fps, VideoEncoderClass, signal);
	if (signal?.aborted) throw abortError();
	const chunks = [];
	let decoderConfig = null;
	const forgetConfig = () => forgetEncoderConfig(VideoEncoderClass, width, height, fps);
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
		// The phase callback may have cancelled the export.
		if (signal?.aborted) throw abortError();
		const topDown = new Uint8ClampedArray(width * height * 4);
		const frameMicros = 1_000_000 / fps;
		// A key frame every two seconds keeps the file seekable.
		const keyFrameInterval = Math.max(1, Math.round(fps * 2));
		try {
			encoder.configure(config);
		} catch (error) {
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
				timestamp: Math.round(index * frameMicros),
				duration: Math.round(frameMicros),
			});
			try {
				encoder.encode(videoFrame, { keyFrame: index % keyFrameInterval === 0 });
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
		closeEncoder();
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
