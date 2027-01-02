import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { createHash } from "node:crypto";
import { cpSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { scenePreview } from "./bin/scene/serve.mjs";
import { threeAddons } from "./scene/three-addons.js";

const { version } = JSON.parse(readFileSync("package.json", "utf8"));
const pages = ["", "studio/", "ai-camera-control/", "greybox-to-video/", "previs-software/", "seedance-camera-control/", "privacy/",
	"ai-video-canvas/", "compare/", "compare/cozyclay-vs-higgsfield/", "compare/cozyclay-vs-krea/", "compare/cozyclay-vs-flora/", "compare/cozyclay-vs-nomi/",
	"compare/cozyclay-vs-blender-for-previs/", "compare/cozyclay-vs-previs-pro/", "tools/ai-video-cost-calculator/"];
const scene = resolve("scene/content.js");

// Serve raw scene bytes through the same revision protocol as the installer.
// React changes still use Vite's normal HMR path.
function devScene() {
	const preview = scenePreview(scene);
	return {
		name: "scene-dev",
		apply: "serve",
		configureServer(server) {
			server.middlewares.use((req, res, next) => {
				const path = req.url.split("?", 1)[0];
				if (["/", "/app", "/app/", "/app/index.html"].includes(path)) {
					res.writeHead(302, { location: "/scene/" + req.url.slice(path.length) }).end();
					return;
				}
				if (path === "/sw.js") {
					// Retire an old production worker when a dev server reuses its port.
					res.writeHead(200, { "Content-Type": "text/javascript", "Cache-Control": "no-store" });
					res.end(readFileSync("tools/dev/unregister-sw.js"));
					return;
				}
				if (path.startsWith("/scene/")) {
					const port = server.httpServer.address().port;
					if (!["localhost:" + port, "127.0.0.1:" + port].includes(req.headers.host)) {
						res.writeHead(403).end();
						return;
					}
					if (preview.handle(req, res, path)) return;
				}
				next();
			});
		},
		transformIndexHtml(html, context) {
			return context.filename === resolve("scene/index.html") ? preview.inject(html) : html;
		},
		hotUpdate({ file }) {
			if (file === scene) return [];
		},
	};
}

// The hosted site reuses the installable editor byte for byte. Only the site
// receives the manifest and service worker. Never copy local model directories.
function publishSite() {
	return {
		name: "scene-site",
		apply: "build",
		writeBundle({ dir }) {
			const editor = resolve("dist/scene-node");
			cpSync("public", dir, { recursive: true, filter: path => !/(?:^|[\\/])(?:models|lowvis)$/.test(path) });
			for (const name of ["assets", "scene", "three"]) cpSync(resolve(editor, name), resolve(dir, name), { recursive: true });
			const html = readFileSync(resolve(editor, "scene/index.html"), "utf8").replace("</head>", [
				'<link rel="manifest" href="/manifest.webmanifest" />',
				'<link rel="apple-touch-icon" href="/icons/apple-touch-icon.png" />',
				'<script src="/register-sw.js" defer></script>',
				'</head>',
			].join("\n"));
			mkdirSync(resolve(dir, "app"), { recursive: true });
			for (const name of ["app", "scene"]) writeFileSync(resolve(dir, name, "index.html"), html);
			const revision = createHash("sha256").update(html).update(readFileSync(resolve(editor, "scene/content.js"))).digest("hex");
			writeFileSync(resolve(dir, "sw.js"), readFileSync("public/sw.js", "utf8").replace("__SCENE_REVISION__", revision));
		},
	};
}

export default defineConfig({
	base: "/",
	build: {
		outDir: "dist/site",
		copyPublicDir: false,
		rollupOptions: { input: pages.map(page => resolve(page + "index.html")) },
	},
	server: { host: "127.0.0.1", port: 5180 },
	plugins: [
		react(), devScene(), { ...threeAddons(), apply: "serve" }, publishSite(),
		{ name: "cozyclay-landing-version", transformIndexHtml: html => html.replaceAll("%COZYCLAY_VERSION%", version) },
	],
});
