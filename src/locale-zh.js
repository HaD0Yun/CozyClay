// Simplified Chinese copy keyed by the English defaults passed to ko().
import { ZH_APP } from "./locale-zh/app.js";
import { ZH_LABELS } from "./locale-zh/labels.js";
import { ZH_PANELS } from "./locale-zh/panels.js";
import { ZH_SHELL } from "./locale-zh/shell.js";
import { ZH_TIMELINE } from "./locale-zh/timeline.js";
import { ZH_WORKSPACE } from "./locale-zh/workspace.js";

export const ZH = Object.freeze({
	...ZH_APP,
	...ZH_LABELS,
	...ZH_PANELS,
	...ZH_SHELL,
	...ZH_TIMELINE,
	...ZH_WORKSPACE,
});
