// The motion compile worker: runs compile jobs (the kernel's motion.v3.compileJob, motion-v3.js compileJob) off the
// editor's main thread, one at a time in arrival order, and answers each { id } with { id, value } (the take's typed
// arrays transferred) or { id, error }. The kernel module loads in this worker on its first message; messages that
// arrive while it loads wait for it, in order.
const kernel = import("./motion-v3.js");

const buffersOf = value => {
	const take = value?.take;
	if (!take) return [];
	const arrays = [take.rot, take.hips, ...Object.values(take.objects ?? {}).flatMap(t => Object.values(t))];
	return [...new Set(arrays.filter(a => ArrayBuffer.isView(a)).map(a => a.buffer))];
};

self.onmessage = ({ data: { id, job } }) => {
	kernel.then(({ compileJob }) => {
		let answer;
		try { answer = compileJob(job); } catch (error) { answer = { error: { message: error?.message ?? String(error), code: error?.code ?? null, name: error?.name ?? "Error" } }; }
		if (answer.error) self.postMessage({ id, error: answer.error });
		else self.postMessage({ id, value: answer.value }, buffersOf(answer.value));
	}, error => self.postMessage({ id, error: { message: `the kernel's motion functions did not load: ${error?.message ?? error}`, code: null, name: "Error" } }));
};
