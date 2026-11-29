// A local stand-in for the model proxy the writer's harness talks to (src/lowvis/pi/harness.mjs on CLIPROXY_BASE_URL):
// it lists one model and answers each model request of a run with the next scripted motion call (its arguments as
// JSON; a list of arguments: that many calls in one message), and after the last one with a text report. For the tests
// of the writer's run (verify-writer-early.mjs).
//   const proxy = await fakeWriterProxy([{ scene }, { spec, report }]);  runScene({ ..., env: proxy.env });  proxy.close()
import { once } from "node:events";
import { createServer } from "node:http";

export const MODEL = "claude-opus-5-5", REPORT = "The figure walks to the crate.\nMissing: none";
const events = list => list.map(event => `event: ${event.type}\ndata: ${JSON.stringify(event)}\n\n`).join("");

/** calls: the arguments of each motion call (or a list of them), one entry per model request; requests: what each request carried. */
export async function fakeWriterProxy(calls) {
	const requests = [];
	const server = createServer(async (req, res) => {
		const chunks = [];
		for await (const chunk of req) chunks.push(Buffer.from(chunk));
		if (req.method === "GET") { res.writeHead(200, { "content-type": "application/json" }).end(JSON.stringify({ data: [{ id: MODEL, owned_by: "anthropic" }] })); return; }
		const body = JSON.parse(Buffer.concat(chunks).toString("utf8")), step = body.messages.filter(message => message.role === "assistant").length;
		requests.push(body);
		const tool = step < calls.length, usage = { input_tokens: 100, output_tokens: 0 }, blocks = tool ? [].concat(calls[step]) : [null];
		res.writeHead(200, { "content-type": "text/event-stream" });
		res.end(events([
			{ type: "message_start", message: { id: `msg-${step}`, type: "message", role: "assistant", content: [], model: body.model, stop_reason: null, stop_sequence: null, usage } },
			...blocks.flatMap((args, index) => [
				{ type: "content_block_start", index, content_block: tool ? { type: "tool_use", id: `w-${step}${index ? `-${index}` : ""}`, name: "motion", input: {} } : { type: "text", text: "" } },
				{ type: "content_block_delta", index, delta: tool ? { type: "input_json_delta", partial_json: JSON.stringify(args) } : { type: "text_delta", text: REPORT } },
				{ type: "content_block_stop", index },
			]),
			{ type: "message_delta", delta: { stop_reason: tool ? "tool_use" : "end_turn", stop_sequence: null }, usage: { output_tokens: 5 } },
			{ type: "message_stop" },
		]));
	});
	server.listen(0, "127.0.0.1"); await once(server, "listening");
	const base = `http://127.0.0.1:${server.address().port}`;
	return { requests, env: { CLIPROXY_BASE_URL: base, CLIPROXY_API_KEY: "local-test-key" }, close: () => new Promise(resolve => { server.close(resolve); server.closeAllConnections(); }) };
}
