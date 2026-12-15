// The production editor defaults to Korean. English text contracts use the
// same stored preference as the browser, set before the first locale import.
Object.defineProperty(globalThis, "localStorage", { configurable: true, value: { getItem: name => name === "cozyclay.locale" ? "en" : null } });
