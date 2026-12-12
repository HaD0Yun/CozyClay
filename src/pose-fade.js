export const POSE_FADE_DEFAULT = 0.2;
export const POSE_FADE_STORAGE_KEY = "cozyclay.poseObjectOpacity";

export function readPoseFadeOpacity(storage = globalThis.localStorage) {
	const value = Number(storage?.getItem?.(POSE_FADE_STORAGE_KEY));
	return storage?.getItem?.(POSE_FADE_STORAGE_KEY) == null || !Number.isFinite(value)
		? POSE_FADE_DEFAULT
		: Math.min(1, Math.max(0, value));
}

export function writePoseFadeOpacity(value, storage = globalThis.localStorage) {
	try { storage?.setItem?.(POSE_FADE_STORAGE_KEY, String(value)); } catch { return; }
}
