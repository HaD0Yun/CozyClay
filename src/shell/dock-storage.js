export function readStored(key) {
	try {
		return globalThis.localStorage?.getItem(key) ?? null;
	} catch {
		return null;
	}
}

export function writeStored(key, value) {
	try {
		globalThis.localStorage?.setItem(key, value);
	} catch (error) {
		console.warn(`[cozyclay] could not store ${key}`, error);
	}
}
