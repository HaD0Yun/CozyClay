// The editor opens in English unless a language has already been chosen,
// whatever language the browser or the operating system is set to.
// The locale is fixed for the lifetime of the page — every label goes through
// ko() at render time, so switching saves the choice and reloads.
//
// Chinese lives in a central dictionary (locale-zh.js) keyed by the English
// default, so the call sites stay unchanged upstream. A third argument
// overrides the dictionary where one English string needs two translations.
import { ZH } from "./locale-zh.js";

const KEY = "cozyclay.locale";
const LOCALES = new Set(["en", "ko", "zh"]);

function stored() {
	try {
		const value = localStorage.getItem(KEY);
		return LOCALES.has(value) ? value : null;
	} catch {
		return null;
	}
}

export const LOCALE = stored() ?? "en";
export const isKo = LOCALE === "ko";
export const isZh = LOCALE === "zh";

/** The label for the active locale: Korean text, the Chinese override or dictionary entry, or the English default. */
export function ko(en, koText, zhText) {
	if (isKo) return koText;
	if (isZh) return zhText ?? ZH[en] ?? en;
	return en;
}

export function setLocale(next) {
	if (!LOCALES.has(next)) return;
	try {
		localStorage.setItem(KEY, next);
	} catch {
		// Private mode without storage: the toggle still works for this load.
	}
	window.location.reload();
}
