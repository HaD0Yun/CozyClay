#!/usr/bin/env node
import { reportLaunch, TELEMETRY } from "../installation.mjs";
import { runScene } from "./run.mjs";

await runScene(process.argv.slice(2), { reportLaunch, telemetry: TELEMETRY });
