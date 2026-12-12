#!/usr/bin/env node
// Failure containment: a render error, a lost WebGL context or a full
// localStorage has to end in a message with a way back, never a silent blank
// screen sitting over an autosaving document. The app runs only in a browser,
// so this test checks that the wiring is present in the source.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const read = (path) => readFile(new URL(`../src/${path}`, import.meta.url), "utf8");

// The error boundary wraps the whole tree.
const main = await read("main.jsx");
// StudioReadyMark (studio:ready) sits beside App inside the boundary, so a crashed first render never reports ready.
assert.match(main, /<ErrorBoundary>\s*<App \/>\s*(?:\{\/\*[^}]*\*\/\}\s*)?(?:<StudioReadyMark \/>\s*)?<\/ErrorBoundary>/, "App must render inside the error boundary");
assert.match(main, /addEventListener\("pagehide"[\s\S]*delete window\.__cozyclay/, "reload must clear stale studio QA globals");

const boundary = await read("error-boundary.jsx");
assert.match(boundary, /static getDerivedStateFromError/, "the fallback state must come from the thrown error");
assert.match(boundary, /componentDidCatch/, "a render crash must reach the console");
assert.match(boundary, /window\.location\.reload/, "the crash screen must offer reload as the way back");
assert.match(boundary, /Failed to fetch dynamically imported module/, "a transient module fetch failure must be recognized");
assert.match(boundary, /sessionStorage/, "a module fetch retry must be bounded per browser session");
assert.match(boundary, /role="alert"/, "the crash screen must announce itself to assistive technology");

// A lost graphics device is handled, not ignored: the viewport sees the WebGPU device go (the module's gpu_lost),
// tells the recovery machine (crate cc-viewport stage.rs) and opens a new device; the notice shows meanwhile.
// The studio source spans App.jsx and app-stage.jsx (module-level extraction); pin against both.
const app = (await read("App.jsx")) + (await read("app-stage.jsx")) + (await read("gl-context-recovery.jsx")) + (await read("kernel/view-shadow.js")) + (await read("kernel/view-output.js"));
assert.match(app, /gpu && gpuLost\(\)/, "the viewport must watch for a lost device");
assert.match(app, /recovery\(\)\?\.lost\(\)/, "a lost device must be told to the recovery machine");
assert.match(app, /gpu = await kernel\.startGpu\(\);/, "the viewport must open a new device");
assert.match(app, /recovery\(\)\?\.restored\(\)/, "a new device must settle the loss");
assert.match(app, /clearInterval\(watch\)/, "the device watch must stop on unmount");
assert.match(app, /<GlRecoveryNotice recovery=\{glRecovery\} \/>/, "a lost device must show a notice instead of a black stage");

// Storage writes in render paths cannot throw.
assert.match(app, /try \{\s*localStorage\.setItem\(WORKSPACE_LAYOUT_KEY/, "the layout write runs on every panel resize and must survive a full storage");

console.log("PASS failure containment is wired (error boundary, GL context guard, guarded layout write)");
