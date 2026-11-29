// install:first_launch acknowledgement (#1408). The launcher used to mark the first launch done as soon
// as it served the page, so a first page whose analytics were blocked, or that closed before the SDK
// loaded, lost that installation's first launch for good. Now the page tells the launcher only after the
// analytics host answered; otherwise the next launch sends install:first_launch again.
export async function ackFirstLaunch(apiHost, fetchImpl = globalThis.fetch) {
	try {
		// no-cors: an opaque answer is enough; a blocked host (DNS or extension) rejects instead.
		await fetchImpl(`${apiHost}/`, { mode: "no-cors", cache: "no-store" });
		const response = await fetchImpl("/__cozyclay/first-launch", { method: "POST" });
		return response.ok;
	} catch {
		return false;
	}
}
