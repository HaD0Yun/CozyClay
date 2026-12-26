#!/usr/bin/env node
import { runScene } from "./run.mjs";

await runScene(process.argv.slice(2));
