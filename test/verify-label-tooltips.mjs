#!/usr/bin/env node
// Issue #102: labels use the selected locale and icon-only actions explain
// themselves to both mouse and keyboard users.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const app = ["shell/TopBar.jsx", "shell/ExportMoreItems.jsx", "panels/SubjectBox.jsx"]
	.map(file => readFileSync(new URL("../src/" + file, import.meta.url), "utf8")).join("\n");
const timeline = readFileSync(new URL("../src/motion/timeline.jsx", import.meta.url), "utf8");
assert.doesNotMatch(app, /"MCP connected"|"MCP offline"/, "the hidden MCP state carries no unseen copy");
assert.match(timeline, /aria-label=\{playing \? ko\("Pause playback", "재생 일시중지"\) : ko\("Play playback", "재생 시작"\)\}/, "the play icon needs an accessible name");
assert.match(timeline, /title=\{ko\("Play \/ pause \(Space\)", "재생\/일시중지 \(Space\)"\)\}/, "the play icon needs a tooltip");
assert.match(app, /title=\{ko\("Download OTIO cut list", "OTIO 컷 목록 다운로드"\)\}/, "the OTIO export item needs a tooltip");
assert.match(app, /aria-label=\{ko\(`Open pose studio for \$\{label\}`, `\$\{label\} 포즈 열기`, `打开 \$\{label\} 的姿势工作室`\)\}/, "the pose glyph needs an accessible name");
assert.match(app, /title=\{ko\(`Pose \$\{label\}`, `\$\{label\} 포즈`, `\$\{label\} 姿势`\)\}/, "the pose glyph keeps a visible tooltip");

console.log("label and icon tooltip checks PASS");
