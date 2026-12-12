#!/usr/bin/env node
if (process.platform === "darwin") await import("./bundle-mac.mjs");
else if (process.platform === "win32") await import("./bundle-windows.mjs");
else throw new Error("Packaging the desktop app requires macOS or Windows");
