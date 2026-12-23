import { query } from "./tools.mjs";

// The editor an MCP client brings with it. Clients start their servers in every folder they open, so nothing listens
// here until a tool needs the saved scene.
export function clientPreview({ file, port, hostSecret }) {
	let server;
	async function listen(at) {
		const { serveScene } = await import("./serve.mjs");
		server = await serveScene({ file, port: at, hostSecret });
		console.error("http://127.0.0.1:" + server.address().port + "/scene/");
	}
	// Whether the port already shows this very scene, for example from cclay scene serve.
	const shared = () => query({ file, port, hostSecret }, "status", {}).then(status => status.serving, () => false);
	return {
		/** The port of the editor for this scene. Another scene on the asked port keeps it, and this one takes a free port. */
		async open() {
			if (server) return server.address().port;
			try { await listen(port); }
			catch (error) {
				if (error.code !== "EADDRINUSE") throw error;
				if (await shared()) return port;
				await listen(0);
			}
			return server.address().port;
		},
		close() {
			server?.close();
			server?.closeAllConnections();
		},
	};
}
