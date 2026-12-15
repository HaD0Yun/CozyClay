import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { resolve } from "node:path";
import { readFileSync } from "node:fs";
import { poserModelFlag } from "../src/poser/build-plugin.js";

// The Desktop node reuses the Studio shell with its own startup and trusted scene.
// The local preview serves the optional pose network separately, on demand.
export default defineConfig({
  publicDir: false,
  define: { "import.meta.env.VITE_THREE_NODE": JSON.stringify("1") },
  build: {
    outDir: "dist/scene-node",
    rollupOptions: { input: resolve("scene/index.html") },
  },
  worker: { format: "es" },
  plugins: [
    react(), poserModelFlag(),
    {
      name: "scene-source",
      generateBundle() {
        this.emitFile({ type: "asset", fileName: "scene/content.js", source: readFileSync("scene/content.js") });
      },
    },
  ],
});
