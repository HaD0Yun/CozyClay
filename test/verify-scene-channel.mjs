import assert from "node:assert/strict";
import { createServer } from "node:http";
import { mkdtempSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { sceneChannel } from "../bin/scene/channel.mjs";
import { readScene } from "../bin/scene/file.mjs";

const root = mkdtempSync(join(tmpdir(), "cozyclay-channel-"));
const file = join(root, "content.js");
writeFileSync(file, "export default 1;\n");
const channel = sceneChannel(file);
const server = createServer((req, res) => void channel(req, res, req.url.split("?", 1)[0]));
await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
const host = `127.0.0.1:${server.address().port}`;
const origin = `http://${host}`;
const eventsResponse = await fetch(`${origin}/scene/events`, { headers: { origin, host } });
assert.equal(eventsResponse.status, 200);
assert.equal(eventsResponse.headers.get("content-type"), "text/event-stream");
const reader = eventsResponse.body.getReader();
const decoder = new TextDecoder();
let buffer = "";
const queued = [];
const waiters = [];
let ended = false;
function dispatch(event) {
	const waiter = waiters.shift();
	if (waiter) waiter(event);
	else queued.push(event);
}
async function pump() {
	try {
		while (true) {
			const { value, done } = await reader.read();
			if (done) break;
			buffer += decoder.decode(value, { stream: true });
			while (buffer.includes("\n\n")) {
				const at = buffer.indexOf("\n\n");
				const frame = buffer.slice(0, at);
				buffer = buffer.slice(at + 2);
				const data = frame.split("\n").find(line => line.startsWith("data: "));
				if (data) dispatch(JSON.parse(data.slice(6)));
			}
		}
	} finally {
		ended = true;
		while (waiters.length) waiters.shift()(null);
	}
}
const pumping = pump();
const nextEvent = (timeout = 1000) => new Promise((resolve, reject) => {
	if (queued.length) return resolve(queued.shift());
	if (ended) return resolve(null);
	const timer = setTimeout(() => {
		const at = waiters.indexOf(resolveEvent);
		if (at >= 0) waiters.splice(at, 1);
		reject(new Error(`Timed out waiting for SSE event after ${timeout} ms`));
	}, timeout);
	function resolveEvent(event) { clearTimeout(timer); resolve(event); }
	waiters.push(resolveEvent);
});

try {
	const initial = await nextEvent();
	assert.equal(initial.revision, readScene(file).revision);
	const unchanged = initial.revision;
	const stamp = Date.now() / 1000;
	for (let i = 0; i < 5; i += 1) {
		utimesSync(file, stamp + i / 1000, stamp + i / 1000);
		await new Promise(resolve => setTimeout(resolve, 250));
	}
	await assert.rejects(nextEvent(1250), /Timed out waiting for SSE event/, "unchanged mtime callbacks are coalesced");
	writeFileSync(file, "export default 2;\n");
	const changed = await nextEvent(500);
	assert.notEqual(changed.revision, unchanged);
	assert.equal(changed.revision, readScene(file).revision);

	const query = fetch(`${origin}/scene/query`, {
		method: "POST",
		headers: { "content-type": "application/json" },
		body: JSON.stringify({ action: "status", scope: readScene(file).scope, revision: changed.revision }),
	});
	const request = await nextEvent();
	assert.equal(request.action, "status");
	const reply = await fetch(`${origin}/scene/reply`, {
		method: "POST",
		headers: { origin, host, "content-type": "application/json" },
		body: JSON.stringify({ id: request.id, result: { receipt: "kept" } }),
	});
	assert.equal(reply.status, 200);
	const result = await query;
	assert.equal(result.status, 200);
	assert.deepEqual(await result.json(), { receipt: "kept", connected: true });
	console.log("PASS scene SSE coalesces unchanged revisions and preserves live receipts");
} finally {
	await reader.cancel();
	channel.close();
	await pumping.catch(() => {});
	await new Promise(resolve => server.close(resolve));
	rmSync(root, { recursive: true, force: true });
}
