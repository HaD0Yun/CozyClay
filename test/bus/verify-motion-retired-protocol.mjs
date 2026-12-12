import assert from 'node:assert/strict';
import { test } from 'node:test';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { LiveHub, DEFAULT_COMMAND_TIMEOUT_MS } from '../../mcp/live-hub.mjs';

function shipped() {
  const scan = root => readdirSync(root, { withFileTypes: true }).flatMap(entry => {
    if (entry.name === 'node_modules') return [];
    if (entry.isDirectory()) return scan(new URL(entry.name + '/', root));
    return /\.(?:js|jsx|mjs)$/.test(entry.name) ? [new URL(entry.name, root)] : [];
  });
  return ['src', 'bin', 'mcp'].flatMap(dir => scan(new URL(`../../${dir}/`, import.meta.url)));
}

test('#452.3: the private candidate and installer owners are gone', () => {
  assert.deepEqual(shipped().filter(path => /createStudioMotionCandidates|commitStudioMotion/.test(readFileSync(path, 'utf8'))), []);
});

test('#452.1: shipped source contains no prepare operation and the sidecar keeps no motion stream decoder', () => {
  const hits = shipped().flatMap(path => readFileSync(path, 'utf8').includes('prepare_motion_install') ? [path.pathname] : []);
  assert.deepEqual(hits, []);
  assert.equal(existsSync(new URL('../../bin/agent/motion-runtime.mjs', import.meta.url)), false);
  for (const name of ['prepare_motion_install', 'verify_motion_candidate', 'repair_motion_candidate', 'commit_motion_candidate']) {
    assert.equal(LiveHub.commandTimeoutMs(name), DEFAULT_COMMAND_TIMEOUT_MS);
    assert.equal(LiveHub.commandMayMutate(name), false);
  }
});
