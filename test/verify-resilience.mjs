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

// A lost GL context is handled, not ignored.
// The studio source spans App.jsx and app-stage.jsx (module-level extraction); pin against both.
const app = (await read("App.jsx")) + (await read("app-stage.jsx")) + (await read("stage-canvas-rigs.jsx")) + (await read("gl-context-recovery.jsx"));
assert.match(app, /addEventListener\("webglcontextlost", onLost\)/, "the stage must listen for a lost GL context");
assert.match(app, /addEventListener\("webglcontextrestored", onRestored\)/, "the stage must listen for a restored GL context");
assert.match(app, /const onLost = \(event\) => \{\s*event\.preventDefault\(\);/, "the lost handler must call preventDefault so the browser can restore the context");
assert.match(app, /removeEventListener\("webglcontextlost", onLost\)/, "the GL context listeners must be removed on unmount");
assert.match(app, /<GlRecoveryNotice recovery=\{glRecovery\} \/>/, "a lost GL context must show a notice instead of a black stage");
assert.match(app, /key=\{glRecovery\.epoch\}/, "a restored context must rebuild the stage on a fresh renderer");

// Storage writes in render paths cannot throw.
assert.match(await read("shell/use-workspace.js"), /try \{\s*localStorage\.setItem\(WORKSPACE_LAYOUT_KEY/, "the layout write runs on every panel resize and must survive a full storage");

console.log("PASS failure containment is wired (error boundary, GL context guard, guarded layout write)");
