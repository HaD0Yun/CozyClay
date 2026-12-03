// The QA browser stands in for a user who confirms "Leave site?". The Studio
// asks before a page with unsaved project changes unloads (#1480); a suite that
// reloads or navigates such a page would otherwise wait on that dialog until its
// load deadline. One browser-level connection attaches to every page target,
// including tabs a suite opens later, and accepts only beforeunload dialogs:
// alert/confirm/prompt stay with the suite that expects them.
export async function acceptLeaveDialogs(browserWsUrl, timeoutMs) {
	const ws = new WebSocket(browserWsUrl);
	await new Promise((resolve, reject) => {
		const timer = setTimeout(() => { ws.close(); reject(new Error("QA dialog guard websocket timed out")); }, timeoutMs);
		ws.addEventListener("open", () => { clearTimeout(timer); resolve(); }, { once: true });
		ws.addEventListener("error", () => { clearTimeout(timer); reject(new Error("QA dialog guard websocket failed")); }, { once: true });
	});
	let seq = 0;
	const attached = new Set();
	// Fire and forget: answers are not awaited, and a target that closed first is no error.
	const send = (method, params = {}, sessionId) => ws.send(JSON.stringify({ id: ++seq, method, params, ...(sessionId ? { sessionId } : {}) }));
	const attach = (info) => {
		if (info.type !== "page" || attached.has(info.targetId)) return;
		attached.add(info.targetId);
		send("Target.attachToTarget", { targetId: info.targetId, flatten: true });
	};
	ws.addEventListener("message", (event) => {
		const message = JSON.parse(event.data);
		const p = message.params;
		if (message.method === "Target.targetCreated") attach(p.targetInfo);
		else if (message.method === "Target.targetDestroyed") attached.delete(p.targetId);
		else if (message.method === "Target.attachedToTarget") send("Page.enable", {}, p.sessionId);
		else if (message.method === "Page.javascriptDialogOpening" && p.type === "beforeunload") {
			send("Page.handleJavaScriptDialog", { accept: true }, message.sessionId);
		}
	});
	// Discovery reports the targets that already exist as targetCreated too.
	send("Target.setDiscoverTargets", { discover: true });
	return { close: () => ws.close() };
}
