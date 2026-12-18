#!/usr/bin/env node
// The prompts of the Studio agent and the task coordinator carry no guidance of the old motion engine (rule 2, rule 3).
import assert from "node:assert/strict";
import { studioSystemPrompt } from "../../bin/agent/studio-motion-reference.mjs";
import { STUDIO_SYSTEM_PROMPT } from "../../bin/agent/studio-prompt.mjs";
import { BOX_FORM_PARAGRAPH, MOTION_TOOL_PARAGRAPH, NO_MOTION_PARAGRAPH } from "../../bin/agent/studio-prompt-lowvis.mjs";
import { MAIN_SYSTEM_PROMPT, mainSystemPrompt } from "../../bin/agent/main-prompt.mjs";

// the forbidden tokens of the plan's todo 4
const FORBIDDEN = ["motion.compile", "motion.describe", "motion.fill", "motion.primitive", "MotionBricks", "motion-reference", "output.observations", "output.stuck", "reachGrip",
	"skill flip", "compile", "qa.blocking", "specId", "smokeCigarette", "spec.objects", "observations.", "motion.sample", "Key the extremes"];

for (const motion of [true, false]) {
	const text = await studioSystemPrompt({ motion });
	assert.deepEqual(FORBIDDEN.filter(token => text.includes(token)), [], `lowvis Studio prompt (motion ${motion})`);
	assert.doesNotMatch(text, /previsMode|storyboard/i);
	assert.ok(text.endsWith(`\n\n${motion ? MOTION_TOOL_PARAGRAPH : NO_MOTION_PARAGRAPH}`));
	assert.ok(text.includes(" People are rig figures: rig characters of model x-bot-tpose. Their body motion comes from the motion tool.\nAsk concise questions"), "one line on people where the cast-style gate was");
	assert.doesNotMatch(text.replace(BOX_FORM_PARAGRAPH, ""), /capsule|proxy|hybrid|cast style|castStyle|cast gate|stand-in figure/i, "nothing on capsule figures or cast styles outside the box form paragraph");
	assert.doesNotMatch(text, /Y Bot|y-bot-tpose/, "a new character is never the old Y Bot body");
}
// the motion tool takes the agent's note; the user's message goes to it by itself (motion-door.mjs)
assert.match(MOTION_TOOL_PARAGRAPH, /The user's message of this turn reaches the tool by itself, as typed\. A text request is your own note:/);
assert.doesNotMatch(MOTION_TOOL_PARAGRAPH, /own words/);
console.log("PASS the lowvis Studio prompt has none of the forbidden tokens");

const coordinator = mainSystemPrompt();
for (const token of ["QA problems", "motion.compile", "design_motion", "capsule", "castStyle", "cast style"]) assert.equal(coordinator.includes(token), false, token);
assert.ok(MAIN_SYSTEM_PROMPT.includes("Carry the project's cast style"), "the old coordinator keeps its cast style");
assert.match(coordinator, /\n8\. Body motion of rig characters is one task that calls its motion tool/);
// the order: the motion task sets up what the bodies use; what needs its result depends on it, light needs only the request
assert.match(coordinator, /adds the characters and every object a body touches, stands on, sits on, holds or moves that the scene lacks/);
assert.match(coordinator, /so their tasks dependsOn the motion task \(not each other\), and no task builds an object a body uses before it; light, sky and ground need only the request\./);
assert.match(coordinator, /which objects the motion uses \(ids and boxes\) and the floor region the bodies cross\./);
assert.match(coordinator, /A task that only makes new things needs no scope key: send an empty scope/);
assert.match(coordinator, /its report is the check of the motion, so it ends done even with verify or an unmet criterion \(its summary carries them\), and the tasks that depend on it start then\./);
assert.match(coordinator, / a new shot needs no key and a range for it over free frames only its shot:<id> \(growing the take, re-timing or moving into frames another shot uses takes timeline\),/);
assert.ok(MAIN_SYSTEM_PROMPT.includes(" a new shot or shot ranges take timeline,"), "the old coordinator keeps its shot rule");
for (const gone of ["In a task the motion tool adds nothing", "When other tasks build what the motion needs", "\"make a cup, then have her pick it up\"", "a camera that frames a motion still being made", "still needs one scope key"]) assert.equal(coordinator.includes(gone), false, gone);
assert.ok(MAIN_SYSTEM_PROMPT.includes("\"make a cup, then have her pick it up\" is one task") && MAIN_SYSTEM_PROMPT.includes("still needs one scope key"), "the old coordinator keeps its text");
// the Studio agent: motion first, dress in place, the report is the check of the motion
// motion first, so the set is built while the writer works; the code still takes either order (test/lowvis/verify-motion-order.mjs)
assert.match(MOTION_TOOL_PARAGRAPH, /When the user asks for body motion, call motion \{ request \} first, before you build or change the set; make first only what it must move but cannot add\./);
// the draft: the stand-ins of the writer's first clip are in the scene and motion_result answers them before the install
// (motion-draft.mjs); the install keeps a stand-in's look and sets the final place and turn (install.js drafted)
assert.match(MOTION_TOOL_PARAGRAPH, /Only a draft with new stand-ins can arrive early/);
assert.match(MOTION_TOOL_PARAGRAPH, /If it says draft: true, dress the stand-ins .* then call motion_result for the installed result/);
assert.match(MOTION_TOOL_PARAGRAPH, /At the install a stand-in keeps the look you gave it and is set to the final motion's place and turn, unless you tilted it or attached it to a body; the result's propsSet says per object what the install changed since the draft/);
for (const gone of ["building", "took a prop", "keeps the size you made it", "top the Studio could not measure", "waits for its result"]) assert.equal(MOTION_TOOL_PARAGRAPH.includes(gone), false, gone);
for (const motion of [true, false]) assert.ok((await studioSystemPrompt({ motion })).includes(" receipt. Make independent calls in the same turn. People are rig figures"), "the general sentence on calls stays for the lowvis agent");
assert.match(MOTION_TOOL_PARAGRAPH, /Give a stand-in its look in place with object\.sculpt \{ id, recipe \}/);
assert.match(MOTION_TOOL_PARAGRAPH, /boxes replaces recipe: .*width,height,depth,x,bottomY,z/);
assert.match(MOTION_TOOL_PARAGRAPH, /An edit of such an object answers motionFit/);
assert.match(MOTION_TOOL_PARAGRAPH, /do not check the body motion again with verify_result\./);
assert.doesNotMatch(MOTION_TOOL_PARAGRAPH, /once the set and the characters the motion needs exist|outside a task/);
// what depends on where the body goes is placed from the result; used is in the result (a plain turn's call answers started)
{
	const after = MOTION_TOOL_PARAGRAPH.slice(MOTION_TOOL_PARAGRAPH.indexOf("If it says draft: true"), MOTION_TOOL_PARAGRAPH.indexOf("Do not move, resize"));
	assert.ok(after.length > 0 && /object\.sculpt/.test(after) && /camera/.test(after), after);
	assert.doesNotMatch(after, /light|does not touch/, "light and what the body does not touch are not named there");
	assert.match(MOTION_TOOL_PARAGRAPH, /its result names in used/);
	assert.doesNotMatch(MOTION_TOOL_PARAGRAPH, /its answer names in used/);
}
{
	const lowvis = await studioSystemPrompt({ motion: true });
	assert.match(lowvis, /\n2\. Staging first, before any camera: the motion tool places the rig characters that move and the objects their bodies use; place the rest of the cast and the set around them\./);
	assert.match(lowvis, /verify_result checks placement and framing for targets/);
	assert.ok(STUDIO_SYSTEM_PROMPT.includes("2. Staging first: place and face the cast") && STUDIO_SYSTEM_PROMPT.includes("verify_result checks placement, framing and motion"), "the old prompt keeps both");
	const { taskHeader } = await import("../../bin/agent/studio-tasks.mjs");
	const task = { taskId: "t1", scope: [], instructions: "x" };
	assert.match(taskHeader(task), /A motion is done at its first take/, "the old task header keeps its take check");
	const header = taskHeader(task, { lowvis: true, deps: [{ taskId: "m", title: "motion", summary: { reply: "Done.", used: "The motion uses these objects as boxes (...)." }, changed: ["sculpt-2"] }] });
	assert.doesNotMatch(header, /contact_sheet|A motion is done/);
	assert.match(header, /\(anchor 7 cm off the bar\)\.\n/);
	assert.match(header, /Earlier task m \(motion\) is done: Done\. It changed: sculpt-2\. The motion uses these objects as boxes \(\.\.\.\)\./);
	// lowvis: no QA problems of a take to report; the user's message as typed rides in the header
	assert.match(header, /what you changed \(receipt ids, ids\) and anything not done\./);
	assert.match(taskHeader(task), /the QA problems left, and anything not done/, "the old header keeps its report line");
	const quoted = taskHeader({ ...task, words: "  그녀가 컵을 들어 \"마신다\"  " }, { lowvis: true });
	assert.ok(quoted.includes("The user's message the coordinator dispatched this from, as typed: \"그녀가 컵을 들어 \"마신다\"\"\n</task>\n\nx"), quoted);
	assert.equal(taskHeader({ ...task, words: "그녀가" }).includes("as typed"), false, "the old header has no quote");
	assert.equal(taskHeader({ ...task, words: null }, { lowvis: true }).includes("as typed"), false, "no words, no line");
}
// guides read on demand: the always-read prompt keeps one line per guide; the old prompt keeps every word
{
	const { GUIDES } = await import("../../bin/agent/studio-guides.mjs");
	const { MOTION_TASK_PARAGRAPH } = await import("../../bin/agent/studio-prompt-lowvis.mjs");
	for (const background of [true, false]) {
		const text = await studioSystemPrompt({ motion: true, background });
		for (const [name, guide] of Object.entries(GUIDES)) for (const sentence of guide.split(/(?<=\.) /).filter(s => !s.includes("SHOT_SIZE"))) {
			assert.equal(text.includes(sentence), false, `${name} guide sentence left in the prompt: ${sentence}`);
			// the light guide states what the lighting check measures and its floors (2026-11-30); the old engine's prompt keeps its own words
			if (name !== "light") assert.ok(STUDIO_SYSTEM_PROMPT.includes(sentence.replace("the derivedSize frame_shot returns is the size you got", "The derivedSize frame_shot returns is the truth about the size you got")) || sentence.startsWith("Shot size vocabulary"), `${name}: the old prompt has it: ${sentence}`);
		}
		assert.match(text, /never stack catalogue primitives for it\. Read inspect_studio \{ scope: "actions", ids: \["object\.sculpt", "object\.duplicate"\] \} once: it has the shapes, repeat, a worked example and the build guide\. Primitives are for ground, walls, slabs and blocking\./);
		assert.match(text, /words in stage\.environment or style change nothing on screen\. Guides to building a thing/);
		assert.match(text, /\n\nCamera: a new view is a cut \(a new shot\), never a fast move\.\n\nPrevis procedure\./);
		assert.match(text, /\n3\. Coverage, screen direction, eyelines and shot sizes: the camera guide\.\n4\. Check: look at the plan[^\n]*\n5\. Ask, infer, omit\./);
		assert.doesNotMatch(text, /\n[6-9]\. /);
		assert.ok(text.endsWith(background ? MOTION_TOOL_PARAGRAPH : MOTION_TASK_PARAGRAPH));
	}
	assert.match(GUIDES.camera, /a SHOT_SIZE warning names a size other than the one asked/);
	// a task's motion tool waits for the motion: no started answer, no motion_result, no draft; its Missing goes by code
	for (const gone of ["answers started", "motion_result", "draft", "propsSet", "meanwhile"]) assert.equal(MOTION_TASK_PARAGRAPH.includes(gone), false, gone);
	assert.match(MOTION_TASK_PARAGRAPH, /no footprint over the floor the feet use\. The motion's result names in gaps each contact the drawn look misses\. Place what stands/);
	assert.match(MOTION_TASK_PARAGRAPH, /The report and its Missing line are the check of the motion: the task's summary carries its Missing line to the coordinator; do not check the body motion again with verify_result\./);
	assert.ok(MOTION_TASK_PARAGRAPH.length < MOTION_TOOL_PARAGRAPH.length);
	assert.match(MOTION_TOOL_PARAGRAPH, /request: true .*self-contained user message/);
	assert.match(MOTION_TOOL_PARAGRAPH, /text note only for information it lacks/);
	assert.doesNotMatch(MOTION_TASK_PARAGRAPH, /request: true/);
	assert.match(MOTION_TOOL_PARAGRAPH, /Unless asked for detail, use two short sentences total for the result and the measured check/);
	assert.match(MOTION_TOOL_PARAGRAPH, /Always include warnings, assumptions, partial results and unresolved issues/);
	assert.doesNotMatch(MOTION_TASK_PARAGRAPH, /two short sentences|needs no plan/);
	console.log("PASS the guides' sentences left the lowvis prompt and are the old prompt's; a task reads no started answer");
}
// the Missing line is added to the coordinator's reply by code (main-agent.mjs), and the task quotes the user's message itself
assert.match(coordinator, /missing field \("Missing: \.\.\."\) is the motion tool's own Missing line: it is added to your reply as written, once\./);
assert.match(coordinator, / The task reads the user's message as typed; start with the scene facts \(ids, positions, the character\), then the job and what to keep\./);
assert.doesNotMatch(coordinator, /repeat it to the user|quoted word for word|a task builds each kind of visible prop|Primitives are for ground/);
assert.match(coordinator, /\n12\. Scenery: in task instructions name the things and how many, never primitive kinds \(no "cylinder trunk plus cone"\), and leave out ground cover and clutter \(grass, pebbles\) unless the user asks\. A task that only makes new things needs no scope key/);
assert.ok(MAIN_SYSTEM_PROMPT.includes("Start with the user's request quoted word for word") && MAIN_SYSTEM_PROMPT.includes("a task builds each kind of visible prop"), "the old coordinator keeps its text");
console.log("PASS the lowvis coordinator prompt has no QA problems, motion.compile or design_motion");
