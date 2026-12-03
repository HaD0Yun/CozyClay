// The counts of one writer run, from its record (harness.mjs record.counts), for the measurement that reads run.json:
// what the writer's calls sent and got, the audit's counts (audit.mjs: redundant calls, mistakes, sweeps, the longest
// streak on one moment), what the tool told once (the manual's parts) or did not repeat (hush.mjs), the Studio reads
// before the compiles and the kept motion's baseline. Nothing here is told to the writer.
const sum = (list, f) => list.reduce((n, x) => n + (f(x) ?? 0), 0);

export function countsOf(record) {
	const shots = record.calls?.shots ?? [], u = record.unnecessary ?? {}, sent = s => s.sent ?? [];
	const base = shots.find(s => s.baseline)?.baseline ?? null;
	return {
		modelCalls: record.modelCalls ?? 0, shots: shots.length, compiles: record.compiles ?? 0,
		rejected: shots.filter(s => s.status === "rejected").length, placed: shots.filter(s => s.status === "placed").length, blocked: shots.filter(s => s.status === "blocked").length,
		lookOnly: shots.filter(s => sent(s).length && sent(s).every(k => k === "look")).length, edits: shots.filter(s => sent(s).includes("edit")).length, wholeSpecs: shots.filter(s => sent(s).includes("spec")).length, wholeScenes: shots.filter(s => sent(s).includes("scene")).length,
		reportsRefused: shots.filter(s => /The report was not taken/.test(s.text ?? "")).length,
		redundant: u.redundant ?? 0, mistakes: u.mistakes ?? 0, sweeps: u.sweeps ?? 0, streak: u.streak ?? 0,
		partsTold: (record.parts ?? []).length, partsAtRequest: (record.parts ?? []).filter(p => p.at === "request").length,
		hushedLines: sum(shots, s => s.hushed?.lines), hushedChars: sum(shots, s => s.hushed?.chars), answerChars: sum(shots, s => s.text?.length),
		reshapeReads: record.reshape?.ok ?? 0, reshapeUnchanged: record.reshape?.unchanged ?? 0, reshapeMs: record.reshape?.ms ?? 0,
		baselineMs: base?.ms ?? 0, baselineAhead: base ? base.at.startsWith("ahead") : null,
		measureMs: sum(shots, s => s.measureMs), drawMs: sum(shots, s => s.drawMs), tellMs: sum(shots, s => s.tellMs), encodeMs: sum(shots, s => s.encodeMs),
		safetyShots: record.safety?.shots ?? null, safetyHit: record.safety?.hit ?? null,
	};
}
