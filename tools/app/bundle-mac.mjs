#!/usr/bin/env node
// Makes dist-app/CozyClay.app: the app (native/app) with everything it starts inside, so that it runs on a Mac with
// no Node and no Rust installed.
//
//   CozyClay.app/Contents/MacOS/cozyclay-app        the window (native/app, cargo build --release)
//   CozyClay.app/Contents/Resources/studio/         what the npm package ships (npm pack's own file list, with the
//                                                   built dist) and the production node_modules
//   CozyClay.app/Contents/Resources/runtime/node    the Node program running this script, unless --system-node
//   CozyClay.app/Contents/Resources/runtime/cozykernel  optional override; the app normally serves the scene kernel
//   CozyClay.app/Contents/Resources/CozyClay.icns   from public/icons/icon-512.png
//
// usage: node tools/app/bundle-mac.mjs [--app <cozyclay-app binary>] [--kernel <cozykernel binary>] [--out <folder>] [--system-node]
// The page must be built first (npm run build). Without --app the binary is taken from
// $CARGO_TARGET_DIR/release, else from each package's own target/release. The bundle is signed ad hoc (codesign -s -),
// which lets it start on the Mac that made it; another Mac's Gatekeeper asks before the first start.
import { execFileSync } from "node:child_process";
import { join } from "node:path";
import { assemble, inputs, publishBundle } from "./resources.mjs";
import { finishMac } from "./finish-mac.mjs";

if (process.platform !== "darwin") throw new Error("Run the macOS packager on macOS (codesign, sips, iconutil)");
const config = inputs();
const { app, summary } = publishBundle(config.out, "CozyClay.app", "Contents/MacOS/cozyclay-app", folder => {
	const report = assemble(join(folder, "Contents"), config);
	finishMac(folder);
	return report;
});

const kb = Number(execFileSync("du", ["-sk", app], { encoding: "utf8" }).split(/\s/)[0]);
console.log(`bundle-mac: ${app}: ${(kb / 1024).toFixed(0)} MiB (${summary}, node ${process.version}, signed ad hoc)`);
