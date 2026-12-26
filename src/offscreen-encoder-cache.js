const CACHE_LIMIT = 8;
const cache = new WeakMap();

function bucket(VideoEncoderClass) {
	if ((typeof VideoEncoderClass !== "function") && (typeof VideoEncoderClass !== "object" || VideoEncoderClass === null)) return null;
	let value = cache.get(VideoEncoderClass);
	if (!value) { value = new Map(); cache.set(VideoEncoderClass, value); }
	return value;
}

function key(width, height, fps) {
	return `${width}x${height}@${fps}`;
}

export function getEncoderConfig(VideoEncoderClass, width, height, fps) {
	return bucket(VideoEncoderClass)?.get(key(width, height, fps));
}

export function setEncoderConfig(VideoEncoderClass, width, height, fps, config) {
	const value = bucket(VideoEncoderClass);
	if (!value) return;
	value.set(key(width, height, fps), config);
	while (value.size > CACHE_LIMIT) value.delete(value.keys().next().value);
}

export function forgetEncoderConfig(VideoEncoderClass, width, height, fps) {
	bucket(VideoEncoderClass)?.delete(key(width, height, fps));
}
