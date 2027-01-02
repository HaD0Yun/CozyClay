import { useSyncExternalStore } from "react";
import { writtenAt } from "./endless.js";
import { noteSourceFailed } from "./telemetry.js";

// Keep the browser stack private. The host owns the matching revision and
// can show a small excerpt even if this update is about to be rolled back.
export function sourceFailure(error, revision) {
	const result = { error: error?.message || String(error) || "Scene failed to load." };
	const prefix = revision ? "/scene/content.js?revision=" + revision + ":" : null;
	for (const line of String(error?.stack || "").split("\n").slice(1)) {
		if (prefix) {
			const start = line.indexOf(prefix);
			if (start < 0) continue;
			const match = /^(\d+):(\d+)/.exec(line.slice(start + prefix.length));
			if (match) { result.sourceAt = [Number(match[1]), Number(match[2])]; break; }
		} else {
			const match = /blob:[^)\s]+:(\d+):(\d+)/.exec(line);
			if (match) { result.sourceAt = [Number(match[1]), Number(match[2])]; break; }
		}
	}
	if (result.sourceAt) result.sourceAt = writtenAt(revision ?? null, result.sourceAt);
	return result;
}

export function formatSourceError({ error, sourceAt }) {
	return sourceAt ? `${error} (Scene ${sourceAt[0]}:${sourceAt[1]})` : error;
}

const emptySubscribe = () => () => {};
const emptySnapshot = () => null;

export function createRuntimeErrors(revision) {
	let last = null, lastKey = null, failedFrame;
	const listeners = new Set();
	const emit = () => { for (const fn of listeners) fn(); };
	function record(error, frame) {
		const issue = sourceFailure(error, revision);
		const key = issue.error + "@" + (issue.sourceAt?.join(":") ?? "");
		if (last && lastKey === key && last.frame === frame) return;
		const sameShown = last !== null && lastKey === key;
		last = { ...issue, frame, text: formatSourceError(issue) };
		lastKey = key;
		if (!sameShown) { noteSourceFailed("run", error); emit(); }
	}
	return {
		record,
		current: () => last,
		subscribe(fn) { listeners.add(fn); return () => listeners.delete(fn); },
		seek(source, frame) {
			if (frame === failedFrame) return false;
			try {
				source.seek(frame);
				failedFrame = undefined;
				if (last) { last = null; lastKey = null; emit(); }
				return true;
			} catch (error) {
				failedFrame = frame;
				record(error, frame);
				return false;
			}
		},
	};
}

export function useRuntimeError(source) {
	const tracker = source?.runtimeErrors;
	return useSyncExternalStore(tracker ? tracker.subscribe : emptySubscribe, tracker ? tracker.current : emptySnapshot, emptySnapshot);
}

export const seekStage = (source, frame) => source.runtimeErrors ? source.runtimeErrors.seek(source, frame) : source.seek(frame);
