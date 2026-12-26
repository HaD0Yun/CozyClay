// English text contracts store the choice themselves, the way the browser does and
// before the first locale import, so they do not lean on the editor's default.
Object.defineProperty(globalThis, "localStorage", { configurable: true, value: { getItem: name => name === "cozyclay.locale" ? "en" : null } });
