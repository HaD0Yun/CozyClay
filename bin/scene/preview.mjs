import { query } from "./tools.mjs";

/** Whether a port already shows this very scene, for example from cclay scene serve. An editor too busy to answer shows it too. */
export const showsScene = scene => query(scene, "present", {})
	.catch(error => error.message === "Unknown scene query." ? query(scene, "status", {}) : Promise.reject(error)) // an older server
	.then(status => status.serving, error => error.sameScene === true);

// The editor an MCP client brings with it. Clients start their servers in every folder they open, so nothing listens
// here until a tool needs the saved scene.
export function clientPreview({ file, port, hostSecret, onOpen, telemetry }) {
	let server, opening, shown = false;
	async function listen(at) {
		const { serveScene } = await import("./serve.mjs");
		server = await serveScene({ file, port: at, hostSecret, onOpen, telemetry });
		console.error("http://127.0.0.1:" + server.address().port + "/scene/");
	}
	async function find() {
		try { await listen(port); }
		catch (error) {
			if (error.code !== "EADDRINUSE") throw error;
			// Once it has shown this scene it is not left for an empty editor on another port.
			shown ||= await showsScene({ file, port, hostSecret });
			if (shown) return port;
			await listen(0);
		}
		return server.address().port;
	}
	return {
		/** The port of the editor for this scene. Another scene on the asked port keeps it, and this one takes a free port.
		 * Calls that come together open one editor. */
		async open() {
			if (server) return server.address().port;
			return opening ??= find().finally(() => { opening = null; });
		},
		close() {
			server?.close();
			server?.closeAllConnections();
		},
	};
}
