import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { relative, resolve } from "node:path";
import { readFileSync } from "node:fs";
import { errorAreasTable } from "../src/error-where-plugin.js";
import { threeAddons } from "./three-addons.js";

// Keep this target independent of the web application even in lazy chunks.
function checkSceneBoundary() {
  const excluded = [
    /^(?:App\.jsx|domains\/motion\.js|motion\/(?:sample-motions|pose-fill)\.js)$/,
    /^(?:(?:studio-|host-)?agent-|shell\/Agent|commands\/|workflow\/|poser\/|motion-v4\/)/,
    /^motion3\/(?:bricks\/|compiler\/(?!(?:math|skeleton)\.js$))/,
    /^lowvis\/(?!(?:studio\/(?:figure|skin-pose)\.js|studio\/skin\.jsx|looks\/.+|rig17\.(?:js|json))$)/,
  ];
  return {
    name: "scene-boundary",
    generateBundle() {
      for (const id of this.getModuleIds()) {
        const path = relative("src", id.split("?")[0]).replaceAll("\\", "/");
        if (excluded.some(rule => rule.test(path)) || /\/node_modules\/(?:onnxruntime-web|posthog-js)\//.test(path)) {
          this.error("Unexpected application dependency in scene editor: " + path);
        }
      }
    },
  };
}

const resources = [
  "fonts/ibm-plex-sans-400-latin.woff2", "fonts/ibm-plex-sans-500-latin.woff2", "fonts/ibm-plex-sans-600-latin.woff2",
  "fonts/jetbrains-mono-400-latin.woff2", "fonts/jetbrains-mono-500-latin.woff2",
  "fonts/IBM-Plex-Sans-OFL.txt", "fonts/JetBrains-Mono-OFL.txt",
  "icons/icon-192.png",
];

// The Desktop node reuses the Studio shell with its own startup and trusted scene.
export default defineConfig({
  publicDir: false,
  // The usage events leave through a few lines of our own, not the analytics SDK the website loads.
  resolve: { alias: [{ find: /^posthog-js(\/.*)?$/, replacement: resolve("src/telemetry-client.js") }] },
  define: {
    "import.meta.env.VITE_THREE_NODE": JSON.stringify("1"),
    "import.meta.env.VITE_COZYCLAY_VERSION": JSON.stringify(JSON.parse(readFileSync("package.json", "utf8")).version),
  },
  build: {
    outDir: "dist/scene-node",
    rollupOptions: { input: resolve("scene/index.html") },
  },
  worker: { format: "es", plugins: () => [checkSceneBoundary()] },
  plugins: [
    react(),
    errorAreasTable(),
    checkSceneBoundary(),
    threeAddons(),
    {
      name: "scene-source",
      generateBundle() {
        for (const fileName of resources) {
          this.emitFile({ type: "asset", fileName, source: readFileSync("public/" + fileName) });
        }
        this.emitFile({ type: "asset", fileName: "scene/content.js", source: readFileSync("scene/content.js") });
      },
    },
  ],
});
