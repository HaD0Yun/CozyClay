#!/usr/bin/env node
// Edit › Preferences opens one dialog, restores focus and lists the same shortcuts as Help.
//
// Run: `npm run dev:ui` in one shell, then
//   QA_URL=http://127.0.0.1:5180/app/ node tools/qa-browser.mjs -- \
//     node test/verify-settings-menu-browser.mjs

const port = Number(process.env.CDP_PORT || 9222);
const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
const page = targets.find((target) => target.type === "page" && target.webSocketDebuggerUrl);
if (!page) throw new Error("no page target on the QA browser");

const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
	ws.onopen = resolve;
	ws.onerror = reject;
});

let nextId = 1;
const pending = new Map();
ws.onmessage = (event) => {
	const message = JSON.parse(event.data);
	if (!message.id || !pending.has(message.id)) return;
	const { resolve, reject } = pending.get(message.id);
	pending.delete(message.id);
	if (message.error) reject(new Error(JSON.stringify(message.error)));
	else resolve(message.result);
};
const send = (method, params = {}) => new Promise((resolve, reject) => {
	const id = nextId++;
	pending.set(id, { resolve, reject });
	ws.send(JSON.stringify({ id, method, params }));
});
const evaluate = async (expression) => {
	const result = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
	if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description || "evaluate failed");
	return result.result.value;
};
const waitFor = async (expression, timeoutMs = 20000) => evaluate(`new Promise((resolve) => {
	const ready = () => Boolean(${expression});
	if (ready()) { resolve(true); return; }
	const finish = (ok) => {
		observer.disconnect();
		document.removeEventListener("focusin", check);
		clearTimeout(timer);
		resolve(ok);
	};
	const check = () => { if (ready()) finish(true); };
	const observer = new MutationObserver(check);
	observer.observe(document.body, { childList: true, subtree: true, attributes: true, characterData: true });
	document.addEventListener("focusin", check);
	const timer = setTimeout(() => finish(false), ${timeoutMs});
})`).catch(() => false);

let failures = 0;
const expect = (name, condition, detail = "") => {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
};

const clickAt = async ({ x, y }) => {
	await send("Input.dispatchMouseEvent", { type: "mousePressed", x, y, button: "left", clickCount: 1, buttons: 1 });
	await send("Input.dispatchMouseEvent", { type: "mouseReleased", x, y, button: "left", clickCount: 1, buttons: 0 });
};
const rectCentre = async (selector) => {
	const centre = await evaluate(
		`(() => { const el = document.querySelector(${JSON.stringify(selector)}); if (!el) return null;` +
			` const r = el.getBoundingClientRect(); return { x: Math.round(r.left + r.width / 2), y: Math.round(r.top + r.height / 2) }; })()`,
	);
	if (!centre) throw new Error(`no element matches ${selector} — is the QA browser on the studio page (/app/)?`);
	return centre;
};
const pressKey = async (key, code, keyCode, text) => {
	await send("Input.dispatchKeyEvent", { type: text ? "keyDown" : "rawKeyDown", key, code, windowsVirtualKeyCode: keyCode, text });
	await send("Input.dispatchKeyEvent", { type: "keyUp", key, code, windowsVirtualKeyCode: keyCode });
};

const DIALOG = ".v2-preferences__dialog";
const dialogCount = `document.querySelectorAll('${DIALOG}').length`;
const MENU = "[data-testid=menu-main]";
const PREFERENCES = "[data-testid=menu-preferences]";
expect("the studio top bar renders its one menu", await waitFor(`!!document.querySelector('${MENU}')`, 30000));
expect("Preferences starts closed", (await evaluate(dialogCount)) === 0);
await clickAt(await rectCentre(MENU));
expect("the menu offers the Preferences item", await waitFor(`!!document.querySelector('${PREFERENCES}')`));
expect(
	"the item carries a text label, never an icon alone",
	/\p{Letter}/u.test(await evaluate(`document.querySelector('${PREFERENCES}').textContent`)),
);
await clickAt(await rectCentre(MENU));
expect("clicking the menu again closes it", await waitFor("!document.querySelector('.menubar-menu')"));

// The stage consumes its own presses, and Escape leaves a flyout before the menu that holds it.
await clickAt(await rectCentre(MENU));
await waitFor("document.querySelector('.menubar-menu')");
await clickAt(await rectCentre(".viewport canvas"));
expect("a press on the 3D view closes the menu", await waitFor("!document.querySelector('.menubar-menu')"));
await clickAt(await rectCentre("[data-testid=menu-main]"));
await waitFor("document.querySelector('[data-testid=topbar-export]')");
await clickAt(await rectCentre("[data-testid=topbar-export]"));
await waitFor("document.querySelector('.export-menu')");
await pressKey("Escape", "Escape", 27);
expect("Escape closes the Export flyout first", await waitFor("!document.querySelector('.export-menu') && document.querySelector('.menubar-menu')"));
await pressKey("Escape", "Escape", 27);
expect("and then the menu", await waitFor("!document.querySelector('.menubar-menu')"));


/* ------------------------------------------- keyboard reachability ---- */
await evaluate(`document.querySelector('${MENU}').focus()`);
await pressKey("ArrowDown", "ArrowDown", 40);
expect("ArrowDown on the focused menu opens it with focus inside", await waitFor("document.activeElement?.closest('.menubar-menu[data-menu=main]') != null"));
await pressKey("End", "End", 35);
for (let i = 0; i < 2; i++) await pressKey("ArrowUp", "ArrowUp", 38);
expect("End and two steps up reach Preferences…", await waitFor(`document.activeElement === document.querySelector('${PREFERENCES}')`));
await pressKey("Enter", "Enter", 13, "\r");
expect("Enter opens exactly one Preferences dialog", await waitFor(`${dialogCount} === 1`, 4000));
expect("keyboard focus enters Preferences", await waitFor(`document.activeElement?.closest('${DIALOG}')`, 3000));
expect("Preferences offers English, Korean and Chinese", (await evaluate(
	`[...document.querySelectorAll('${DIALOG} button[data-testid^="settings-locale"]')].map((b) => b.dataset.testid).join(",")`,
)) === "settings-locale-en,settings-locale-ko,settings-locale-zh");
expect(
	"the stored language is marked pressed",
	(await evaluate(`[...document.querySelectorAll('${DIALOG} button[data-testid^=settings-locale]')].filter((b) => b.getAttribute('aria-pressed') === 'true').length`)) === 1,
);

async function toggleSetting(selector) {
	const pressed = `document.querySelector('${selector}').getAttribute('aria-pressed')`;
	const before = await evaluate(pressed);
	await clickAt(await rectCentre(selector));
	expect(selector + " toggles", await waitFor(pressed + " !== '" + before + "'"));
	return evaluate(pressed);
}
const color = await toggleSetting("[data-testid=preferences-auto-color]");
await evaluate("document.querySelectorAll('[data-testid=preferences-nav-item]')[1].click()");
await waitFor("document.querySelector('[data-testid=preferences-grid]')");
const grid = await toggleSetting("[data-testid=preferences-grid]");
const readShortcuts = async (buttons, list) => {
	const trigger = `[...document.querySelectorAll('${buttons}')].find(b => /^(Hotkeys|Keyboard shortcuts|단축키|快捷键|键盘快捷键)$/.test(b.textContent.trim()))`;
	expect("shortcut entry is available in " + buttons, await waitFor(trigger));
	await evaluate(`${trigger}.click()`);
	expect("shortcut list opens in " + list, await waitFor(`document.querySelector('${list} kbd')`));
	return evaluate(`[...document.querySelectorAll('${list} > div')].map(row => [
		row.querySelector('kbd').textContent, row.querySelector('dt').textContent,
	])`);
};
const settingsKeys = await readShortcuts("[data-testid=preferences-nav-item]", "[data-testid=preferences-hotkeys]");
const kActions = settingsKeys.filter(([key]) => key === "K").map(([, action]) => action);
expect("K has distinct frame and pose actions", kActions.length === 2 && kActions[0] !== kActions[1]);
expect("the list omits the obsolete End shortcut", !settingsKeys.some(([key]) => key === "End"));

await pressKey("Escape", "Escape", 27);
expect("Escape closes Preferences", await waitFor(`${dialogCount} === 0`, 4000));
expect(
	"Escape returns focus to the menu that opened Preferences",
	await waitFor(`document.activeElement === document.querySelector('${MENU}')`, 3000),
);

await clickAt(await rectCentre(MENU));
expect("Edit offers Preferences again", await waitFor(`document.querySelector('${PREFERENCES}')`));
await clickAt(await rectCentre(PREFERENCES));
expect("clicking Preferences reopens exactly one dialog", await waitFor(`${dialogCount} === 1`, 4000));
await clickAt(await rectCentre("[data-testid=preferences-close]"));
expect("the close button dismisses Preferences", await waitFor(`${dialogCount} === 0`, 4000));

const show = "[data-testid=view-menu-trigger]";
await clickAt(await rectCentre(show));
expect("the viewport sees both changes immediately", await waitFor(`
	document.querySelector('.auto-color-toggle')?.getAttribute('aria-pressed') === '${color}' &&
	document.querySelector('.grid-view-switch')?.getAttribute('aria-pressed') === '${grid}'`));
await pressKey("Escape", "Escape", 27);
expect("Escape dismisses Show and restores focus", await waitFor(`!document.querySelector('.view-menu') && document.activeElement === document.querySelector('${show}')`));
await clickAt(await rectCentre(show));
await clickAt(await rectCentre("[data-testid=menu-main]"));
expect("another menu dismisses Show", await waitFor("!document.querySelector('.view-menu')"));
const helpKeys = await readShortcuts("[data-testid=menu-shortcuts]", "[data-dialog=shortcuts] .menubar-shortcuts");
expect("Help and Preferences show the same shortcut keys and actions", JSON.stringify(helpKeys) === JSON.stringify(settingsKeys));
await pressKey("Escape", "Escape", 27);

ws.close();
if (failures) process.exit(1);
console.log("all Settings menu browser checks PASS — keyboard reachable");
