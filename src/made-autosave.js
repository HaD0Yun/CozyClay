// When an agent turn closes, what it made goes to the made shelf (made-shelf.js) by itself: no button, no dialog.
// The bus says a turn closed (command-bus.js agent.turn.closed; the App hands every bus event to the window as
// "cozyclay:command", as object-made.js and agent-progress.js read them). The scene is read after the close: a
// cancelled turn has already put back every owner it touched by then (session.cancel before the event), so what it
// made is gone and nothing of it is saved. Which roots are saved is made-card-collect.js's rule; whether a card is
// used again or something is made anew is the model's and the user's choice, not this file's.
import { turnNumber } from "./object-made.js";
import { collectMadeRoots, madeCardFromRoot } from "./made-card-collect.js";
import { madeShelfCards, putMadeCard, refreshMadeShelf } from "./made-shelf.js";
import { ko } from "./locale.js";

// The renderer is loaded only when a card is saved: the kernel's card picture (src/kernel/bind/export.js, thumb.rs).
const lazyThumb = records => import("./kernel/bind/export.js").then(module => module.renderMadeThumb(records));

/**
 * Save the cards the closed turn `turn` (its made.turn number) leaves in `objects` of scene `sceneId`. Answers the
 * ids saved; a card that could not be saved is skipped (warned), the others still go. Without SubtleCrypto no card
 * can take an id, so nothing is drawn or saved. A root the turn itself made is a new object: its save replaces no
 * card (made-shelf.js putMadeCard fresh).
 */
export async function saveMadeTurn({ sceneId, objects, turn }, { openDb, subtle = globalThis.crypto?.subtle, renderThumb = lazyThumb, now = Date.now } = {}) {
	const saved = [];
	if (!subtle?.digest) return saved;
	for (const rootId of collectMadeRoots(objects, turn)) {
		const card = madeCardFromRoot(objects, rootId, { sceneId, madeAt: now() });
		const made = objects.find(row => row?.id === rootId)?.made, fresh = made?.by === "agent" && made.turn === turn;
		try {
			const thumb = await renderThumb(card.records).catch(() => null);
			saved.push(await putMadeCard({ ...card, thumb }, { ...(openDb ? { openDb } : {}), subtle, fresh }));
		} catch (error) {
			console.warn(`[cozyclay] could not save ${card.name} to the made shelf`, error);
		}
	}
	return saved;
}

/** The one notice line for a save: the names of the cards now on the shelf under `ids` (the shelf was just re-read). */
export function madeSavedLine(ids, cards = madeShelfCards() ?? []) {
	const names = ids.map(id => cards.find(card => card.id === id)?.name).filter(Boolean);
	const list = names.length ? names.join(", ") : String(ids.length);
	return ko(`Saved to Props (Agent made): ${list}`, `소품에 저장됨 (에이전트 제작): ${list}`, `已保存到道具（智能体制作）：${list}`);
}

/**
 * Listen for closed agent turns and save what each made. `read` answers the live scene now: { sceneId, objects }.
 * `onSaved` hears one line naming what a turn saved (App's toast, which the Log tab also keeps). Answers the
 * function that stops listening. Saves run one after another, after the close has settled.
 */
export function startMadeAutosave({ read, onSaved, target = globalThis.window, defer = work => setTimeout(work, 0), ...options } = {}) {
	if (typeof read !== "function" || !target?.addEventListener) return () => {};
	void refreshMadeShelf(options);
	let queue = Promise.resolve();
	const onEvent = event => {
		if (event?.detail?.type !== "agent.turn.closed") return;
		const turn = turnNumber(event.detail.turnId);
		if (!turn) return;
		defer(() => {
			const scene = read();
			queue = queue.then(() => saveMadeTurn({ ...scene, turn }, options)).then(ids => { if (ids.length) onSaved?.(madeSavedLine(ids)); }).catch(() => {});
		});
	};
	target.addEventListener("cozyclay:command", onEvent);
	return () => target.removeEventListener("cozyclay:command", onEvent);
}
