// Say why a click or a key did nothing (#973). Chrome shows no title tooltip on a
// disabled button, so the reason a control already carries in `title` was never
// seen; a click on it now shows that reason in a short hint. Keys that need a
// selection (Delete, Ctrl/Cmd+D, F) say so once in a while. Plain DOM, so the
// capture-phase friction listeners can call it without a React round trip.
//
// #1431: the hint for a disabled control sits right next to that control (it used to
// be a toast at the bottom of the screen, far from the Pose tab at the top), and when
// the Studio knows the fix it offers it as a button there (disabled-hint-fixes.js).
// #1435: a click that is a legitimate no-op (an active tool, a crane click) says why
// beside its control too, through the same hint and placement (hintNear).
import { ko } from "./locale.js";
import { placeNear } from "./hint-placement.js";

const SHOW_MS = 2200, FIX_SHOW_MS = 6000, SAME_HINT_GAP_MS = 4000, SELECTION_HINT_GAP_MS = 60_000;

const FALLBACK = {
	tool_pin: () => ko("Select a bone to pin first", "먼저 고정할 뼈를 선택하세요", "请先选择要固定的骨骼"),
	tool_ik: () => ko("Select a character first", "먼저 인물을 선택하세요", "请先选择角色"),
	mode_pose: () => ko("Select a character to pose first", "먼저 포즈를 잡을 인물을 선택하세요", "请先选择要摆姿势的角色"),
	agent_send: () => ko("Type a message first", "먼저 메시지를 입력하세요", "请先输入消息"),
};
const HOSTED_AGENT = () => ko("The agent connects in the local app: npx cozyclay", "에이전트는 로컬 앱에서 연결돼요: npx cozyclay", "智能体需在本地应用中连接：npx cozyclay");

let node = null, hideTimer = null, last = { text: "", at: -Infinity }, lastSelectionHintAt = -Infinity;
let now = () => performance.now(), mount = (text, anchor, fix) => showHint(text, anchor, fix);
// (control, element) => { label, run } | null: the Studio's fix for a disabled control (disabled-hint-fixes.js).
let fixFor = () => null;

/** The public cozyclay.org site, where no local agent server can run. */
function hostedSite() {
	const runtime = globalThis.__COZYCLAY_RUNTIME__;
	if (runtime?.distribution === "npm") return false;
	return /(^|\.)cozyclay\.org$/.test(globalThis.location?.hostname ?? "");
}

function hide() {
	clearTimeout(hideTimer);
	if (node) node.hidden = true;
}

/** Beside `anchor` (the clicked control) when there is one, else where toasts go; `fix` adds its button. */
function showHint(text, anchor, fix) {
	const doc = globalThis.document;
	if (!doc?.body) return;
	if (!node || !node.isConnected) {
		node = doc.createElement("div");
		node.setAttribute("role", "status");
		doc.body.appendChild(node);
	}
	const rect = anchor?.getBoundingClientRect?.();
	const near = rect && rect.width > 0 ? rect : null;
	node.className = near ? "toast friction-hint friction-hint-near" : "toast friction-hint";
	node.replaceChildren(doc.createTextNode(text));
	if (fix) {
		const button = doc.createElement("button");
		button.type = "button";
		button.className = "friction-hint-fix";
		button.textContent = fix.label;
		button.addEventListener("click", () => { hide(); try { fix.run(); } catch (error) { console.warn("[cozyclay] hint fix failed", error); } });
		node.appendChild(button);
	}
	node.style.cssText = near ? "" : "bottom: 64px;";
	node.hidden = false;
	if (near) {
		const view = { width: globalThis.innerWidth ?? 1280, height: globalThis.innerHeight ?? 800 };
		const box = node.getBoundingClientRect();
		const spot = placeNear(near, { width: box.width, height: box.height }, view);
		node.style.left = `${spot.left}px`;
		node.style.top = `${spot.top}px`;
		node.dataset.side = spot.side;
	}
	clearTimeout(hideTimer);
	hideTimer = setTimeout(hide, fix ? FIX_SHOW_MS : SHOW_MS);
}

function show(text, anchor = null, fix = null) {
	if (!text) return;
	const at = now();
	if (text === last.text && at - last.at < SAME_HINT_GAP_MS) return;
	last = { text, at };
	mount(text, anchor, fix);
}

/** A click that is a legitimate no-op (an active tool, a crane click the graph cannot take): its reason, beside it. */
export function hintNear(element, text) {
	try { show(text, element); } catch { /* a hint never affects a click */ }
}

/** The reason a disabled control gives: the hosted agent note, else its own stated reason or title, else the per-control
 * fallback. A control whose title names its action ("Send (Enter)") states the reason in data-disabled-reason. */
function disabledReason(element, control) {
	if (control === "agent_connect" && hostedSite()) return HOSTED_AGENT();
	// data-disabled-reason is sometimes a machine id (no-shots, export-running); only a sentence is shown.
	const reason = (element?.getAttribute?.("data-disabled-reason") || "").trim();
	const own = (/\s/.test(reason) ? reason : element?.getAttribute?.("title") || "").trim().slice(0, 140);
	return own || FALLBACK[control]?.() || null;
}

/** A click on a disabled control (click-friction.js): the reason beside it, and the fix when the Studio has one. */
export function hintDisabledClick(element, control) {
	try {
		const text = disabledReason(element, control);
		if (!text) return;
		let fix = null;
		try { fix = fixFor(control, element) ?? null; } catch { /* the reason still shows */ }
		show(text, element?.closest?.("[data-fid], button, [role='button'], [role='tab']") ?? element, fix);
	} catch { /* a hint never affects a click */ }
}

/** The Studio's fixes for disabled controls (disabled-hint-fixes.js); returns the removal. */
export function setHintFixes(lookup) {
	fixFor = typeof lookup === "function" ? lookup : () => null;
	return () => { fixFor = () => null; };
}

/** Delete, Duplicate or Frame with nothing selected (shortcut-friction.js); at most once a minute. */
export function hintNoSelection() {
	try {
		const at = now();
		if (at - lastSelectionHintAt < SELECTION_HINT_GAP_MS) return;
		lastSelectionHintAt = at;
		show(ko("Select something first", "먼저 무언가를 선택하세요", "请先选择对象"));
	} catch { /* advisory */ }
}

/** Tests only: capture shown hints and drive the clock; returns the restore. */
export function frictionHintSeam({ capture, clock }) {
	const previous = [mount, now];
	mount = capture; now = clock;
	last = { text: "", at: -Infinity }; lastSelectionHintAt = -Infinity;
	return () => { [mount, now] = previous; last = { text: "", at: -Infinity }; lastSelectionHintAt = -Infinity; };
}
