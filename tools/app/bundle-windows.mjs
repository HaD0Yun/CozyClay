#!/usr/bin/env node
// Portable Windows folder. The EXE, loader and Resources travel together.
import { assemble, inputs, publishBundle } from "./resources.mjs";

if (process.platform !== "win32") throw new Error("Run the Windows packager on Windows with WebView2 installed");
const config = inputs();
const { app, summary } = publishBundle(config.out, "CozyClay", "CozyClay.exe", folder => assemble(folder, config));
console.log(`Windows app at ${app} (${summary})`);
