// Playground mode (?embed=playground): a page hosted outside this repo can
// frame the Studio in an iframe with a preset scene, so a visitor can fly the
// camera before installing anything. Nothing here touches storage — such an
// iframe shares the origin with /app/, and a visitor poking at the
// playground must never overwrite scenes they authored in the real studio.

const PLAYGROUND_EMBED = "playground";
const PLAYGROUND_GLOBAL = "__cozyclayPlayground";

export function isPlaygroundEmbed(search) {
	return new URLSearchParams(search ?? "").get("embed") === PLAYGROUND_EMBED;
}

export function takePlaygroundProject() {
	const project = globalThis[PLAYGROUND_GLOBAL];
	return project && typeof project === "object" && project.document ? project : null;
}
