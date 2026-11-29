#!/usr/bin/env node
// First open and guest start (src/guest-start.js). A first open (nothing stored for the address, not an embed or a
// ?scene= launch) goes straight to the stage in a project of its own, with no project chooser. A guest start is a first
// open of the hosted Studio (https) or of an address that asks with ?try. Every first open, hosted or installed, asks
// for a language and plays the demo tutorial (stored agent results); the camera tutorial is one click away at its end.
// A returning visitor keeps what they had.
import { readFileSync } from "node:fs";
import { firstOpen, guestStart, holdFirstOpen } from "../src/guest-start.js";

let failures = 0;
function expect(name, condition, detail = "") {
	console.log(`${condition ? "PASS" : "FAIL"} ${name}${condition ? "" : ` — ${detail}`}`);
	if (!condition) failures += 1;
}
const store = (session) => ({ getItem: (key) => (session && key === "cozyclay.project-session.v1" ? JSON.stringify(session) : null) });
const at = (protocol, search = "") => ({ protocol, search });

expect("hosted, first visit: guest start", guestStart(at("https:"), store(null)) === true);
expect("hosted, a project session exists: the visitor resumes it", guestStart(at("https:"), store({ name: "My Project" })) === false);
const draft = (key) => ({ getItem: (k) => (k === key ? JSON.stringify({ version: 5, activeSceneId: "a", scenes: [] }) : null) });
expect("hosted, an unnamed stored draft and no session: the draft stays", ["cozyclay.scenes.v5", "cozyclay.scenes.v4", "cozyclay.scenes.v1", "cozyclay.scene.v1"].every((key) => guestStart(at("https:"), draft(key)) === false));
expect("self-served (http), first run: a first open, not a guest start", guestStart(at("http:"), store(null)) === false && firstOpen(at("http:"), store(null)) === true);
expect("a first open needs nothing stored: no project session, no scene document", firstOpen(at("http:"), store({ name: "My Project" })) === false && ["cozyclay.scenes.v5", "cozyclay.scenes.v4", "cozyclay.scenes.v1", "cozyclay.scene.v1"].every((key) => firstOpen(at("http:"), draft(key)) === false));
expect("an embed or a ?scene= launch is no first open", firstOpen(at("http:", "?embed=scene"), store(null)) === false && firstOpen(at("https:", "?scene=/scenes/a.cclayproject"), store(null)) === false);
expect("a guest start is always a first open", [at("https:"), at("http:", "?try")].every((where) => guestStart(where, store(null)) && firstOpen(where, store(null))));
expect("a store that cannot be read is a first open, not a crash", firstOpen(at("http:"), { getItem: () => { throw new Error("blocked"); } }) === true);
// A first open lasts until its project exists: the mark kept for the tab carries it past the scene the Studio stores
// itself 400 ms after it mounts, and past the reload a language choice makes.
{
	const tab = (() => { const kept = {}; return { kept, getItem: (key) => kept[key] ?? null, setItem: (key, value) => { kept[key] = String(value); }, removeItem: (key) => { delete kept[key]; } }; })();
	expect("a stored scene ends a first open that was never begun", firstOpen(at("http:"), draft("cozyclay.scenes.v5"), tab) === false);
	holdFirstOpen(true, tab);
	expect("a first open that has begun stays one past the Studio's own stored scene", firstOpen(at("http:"), draft("cozyclay.scenes.v5"), tab) === true && guestStart(at("https:"), draft("cozyclay.scenes.v5"), tab) === true);
	expect("a project session ends it whatever the mark says", firstOpen(at("http:"), store({ name: "My Project" }), tab) === false);
	holdFirstOpen(false, tab);
	expect("once its project exists the mark is gone", Object.keys(tab.kept).length === 0 && firstOpen(at("http:"), draft("cozyclay.scenes.v5"), tab) === false);
	const blocked = { getItem: () => { throw new Error("blocked"); }, setItem: () => { throw new Error("blocked"); }, removeItem: () => { throw new Error("blocked"); } };
	holdFirstOpen(true, blocked);
	expect("a tab store that cannot be used breaks nothing", firstOpen(at("http:"), store(null), blocked) === true && firstOpen(at("http:"), draft("cozyclay.scenes.v5"), blocked) === false);
	// A workflow graph with nodes is the author's work (project.new would replace it); an empty graph is not.
	const graph = (nodes) => ({ getItem: (key) => (key === "cozyclay.workflow.v1" ? JSON.stringify({ version: 1, nodes, edges: [] }) : null) });
	const node = [{ id: "n1", type: "note", position: { x: 0, y: 0 }, data: {} }];
	holdFirstOpen(true, tab);
	expect("a stored workflow graph with nodes is no first open, begun or not", firstOpen(at("http:"), graph(node)) === false && firstOpen(at("http:"), graph(node), tab) === false && guestStart(at("https:"), graph(node)) === false);
	expect("an empty stored workflow graph is still a first open", firstOpen(at("http:"), graph([])) === true);
}
expect("self-served with ?try: guest start", guestStart(at("http:", "?try=1"), store(null)) === true && guestStart(at("http:", "?try"), store(null)) === true);
expect("?try with a project session: the visitor resumes it", guestStart(at("http:", "?try=1"), store({ name: "My Project" })) === false);
expect("an embed never guest-starts", guestStart(at("https:", "?embed=playground"), store(null)) === false && guestStart(at("https:", "?embed=scene"), store(null)) === false);
expect("a ?scene= launch opens its scene, not a guest project", guestStart(at("https:", "?scene=/scenes/a.cclayproject"), store(null)) === false);

const mount = readFileSync(new URL("../src/guest-start-mount.jsx", import.meta.url), "utf8");
expect("what the load is, is read once at mount and held until the project exists", mount.includes("const open = !app?.shared?.playgroundMode && firstOpen(), guest = open && guestStart();") && mount.includes("if (open) holdFirstOpen(true);") && mount.indexOf("holdFirstOpen(false);") > mount.indexOf('run("project.new"'));
const scenes = readFileSync(new URL("../src/domains/scenes.js", import.meta.url), "utf8");
expect("no load starts on the project chooser", scenes.includes("const [projectStartupOpen, setProjectStartupOpen] = useState(false);") && !scenes.includes("guestStart"));
const panel = readFileSync(new URL("../src/panels/ProjectPanel.jsx", import.meta.url), "utf8");
expect("the project panel mounts the guest start", panel.includes("<GuestStart />"));
const source = readFileSync(new URL("../src/guest-start-mount.jsx", import.meta.url), "utf8");
expect("it creates a named project through project.new, and the tutorial waits for it", source.includes('run("project.new", { name:') && source.includes("if (!ready) return null;"));
expect("a guest start gets the tour, after the language and once the project exists; any other first open gets the first-step card", source.includes("useState(first.guest)") && source.includes("<StudioTour onClose={() => setTutorial(false)} />") && source.includes("<FirstStepCard onClose="));
const demo = readFileSync(new URL("../src/demo-tutorial.jsx", import.meta.url), "utf8");
expect("the demo plays one stored project and calls no model", demo.includes('const PROJECT = "cafe.cclayproject";') && demo.includes("fetchJson(PROJECT)") && demo.includes('run("project.openStarter", { id: `${BASE}${PROJECT}`') && !/\/agent\b|sidecar|runMotion/.test(demo));
for (const file of ["cafe.jpg", "cafe.cclayproject"]) expect(`the demo's stored result is shipped: public/tutorial/${file}`, (() => { try { return readFileSync(new URL(`../public/tutorial/${file}`, import.meta.url)).length > 1000; } catch { return false; } })());
const project = JSON.parse(readFileSync(new URL("../public/tutorial/cafe.cclayproject", import.meta.url), "utf8"));
const tutorialScene = project.scenes?.scenes?.[0];
expect("the stored project is a CozyClay project the Studio can open", project.app === "cozyclay" && project.kind === "project" && typeof project.version === "number");
expect("its scene has the built objects, one person and that person's take", tutorialScene?.objects?.length > 0 && tutorialScene.objects.every((o) => typeof o.id === "string" && typeof o.renderer === "string") && tutorialScene.stage?.characters?.length === 1 && Boolean(tutorialScene.stage.characters[0].motionTake));
// The language comes before the project: another language reloads the page, and a reload after the project exists
// would resume it without the tutorial.
const language = readFileSync(new URL("../src/camera-tutorial-language.jsx", import.meta.url), "utf8");
expect("a visitor who never chose a language is asked first, and the project waits for the answer", source.includes("useState(localeChosen)") && source.includes("if (started.current || !open || (guest && !language)) return;") && source.includes("<TutorialLanguage onChosen={() => setLanguage(true)} />"));
expect("the three languages are offered in their own names", ["English", "한국어", "简体中文"].every((name) => language.includes(`label: "${name}"`)));
expect("keeping the page's language saves the choice without a reload; another one reloads into it", language.includes("if (language.id === LOCALE) { keepLocale(); onChosen?.(); } else setLocale(language.id);"));
const stepsText = readFileSync(new URL("../src/camera-tutorial-steps.jsx", import.meta.url), "utf8");
expect("every step's instruction is written in Chinese too", (stepsText.match(/how: /g) ?? []).length === 8 && ["按住鼠标右键拖动", "各按一次", "拉近、推远", "绕着角色转", "添加镜头", "向右拖到", "绘制轨道", "镜头视角"].every((words) => stepsText.includes(words)));

// The tutorial itself: seven steps in the order a camera is learnt, each finished by doing it in the Studio.
const stepsSource = readFileSync(new URL("../src/camera-tutorial-steps.jsx", import.meta.url), "utf8");
const kinds = [...stepsSource.matchAll(/kind: "([a-z]+)"/g)].map((match) => match[1]);
expect("eight steps: controls first, then the camera work", kinds.join(",") === "fly,walk,dolly,orbit,shot,length,rail,play", kinds.join(","));
const tutorial = readFileSync(new URL("../src/studio-tour.jsx", import.meta.url), "utf8");
const tourSteps = readFileSync(new URL("../src/studio-tour-steps.jsx", import.meta.url), "utf8");
expect("the tour has no skip and no close until its end: steps are finished by doing them", !/Skip|건너뛰기|Close tutorial|Next step|I did this|Mark complete/.test(tutorial) && tutorial.includes('addEventListener("cozyclay:nav"'));
const chapters = [...tourSteps.matchAll(/\{ id: "([a-z]+)", label:/g)].map((match) => match[1]);
expect("six chapters: basics, build, motion, camera, rail, model", chapters.join(",") === "basics,build,motion,camera,rail,model", chapters.join(","));
const tourOrder = [...tourSteps.matchAll(/fromCamera\("[a-z]+", "([a-z]+)"|chapter: "[a-z]+", id: "([a-z-]+)"/g)].map((match) => match[1] ?? match[2]);
expect("basics on a cube, the agent's building and motion, the camera set up by hand, then the shot stretched and a rail drawn, refined and played, and last the agent's model connected", tourOrder.join(",") === "fly,walk,dolly,orbit,pick,move,photo,motion,camera-mode,shot,look,lens,aspect,length,rail,refine,play,connect,providers", tourOrder.join(","));
expect("the tour puts one cube on an empty stage for the basics", tutorial.includes('"object.add", { kind: "cube"'));
const controls = readFileSync(new URL("../src/controls.jsx", import.meta.url), "utf8");
expect("the fly camera reports look, walk, dolly and orbit", controls.includes('announceNav("walk", key)') && controls.includes("announceNav(kind)") && controls.includes('announceNav("dolly")'));
for (const selector of [".tl-track.shots .tl-track-add", ".tl-shot-edge.end", ".tl-rail-draw", ".vp-inset", ".dock-shot-look", ".tl-transport .tl-btn.play"]) expect(`a beacon's target is named in the tutorial: ${selector}`, stepsSource.includes(selector));
const telemetry = readFileSync(new URL("../src/guide-telemetry.js", import.meta.url), "utf8");
expect("guide telemetry knows the camera tutorial and its eight steps", telemetry.includes('["animation", "camera", "demo", "first_step"]') && telemetry.includes('["1", "2", "3", "4", "5", "6", "7", "8"]'));
{
	const project = JSON.parse(readFileSync(new URL("../public/tutorial/cafe.cclayproject", import.meta.url), "utf8"));
	expect("the stored motion comes with no shot: the visitor adds the camera box and draws its rail", project.scenes.scenes.every((scene) => (scene.shotDocument?.shots ?? []).length === 0));
	const tour = readFileSync(new URL("../src/studio-tour.jsx", import.meta.url), "utf8");
	expect("the model chapter begins on an empty new project in the Scene tab, with the Agent panel open", tourSteps.includes("enter: clearStage") && tourSteps.includes('"project.new"') && tourSteps.includes('"view.setMode", { mode: "scene" }') && tourSteps.includes("setAgentCollapsed?.(false)"));
	expect("the model chapter walks to Connect a model: the hosted install button, the signed-out card, the menu item, the menu", [".agent-offline-install", 'data-agent-card="signed-out"', ".agent-menu-keys", ".agent-overflow-toggle"].every((selector) => tourSteps.includes(selector)) && tourSteps.includes("done: (now) => now.connectOpen") && tour.includes('useShown(".agent-login")'));
	expect("the provider card, or the install card on the hosted site, ends the tour with Start", tourSteps.includes("final: () => true") && tourSteps.includes('final: ({ role }) => role === "install"') && tour.includes("{final ? <button"));
	expect("the pick step outlines the cube with a line from the card", tour.includes('step.id === "pick" && !done && <ObjectCue'));
	const rail = readFileSync(new URL("../src/camera-tutorial-steps.jsx", import.meta.url), "utf8");
	expect("the refine step brings the rail into the scene view and marks a dot to drag", readFileSync(new URL("../src/studio-tour-steps.jsx", import.meta.url), "utf8").includes("enter: aimAtRail") && tour.includes('step.id === "refine" && !done && <RailDotCue'));
	expect("while a rail is being drawn the card moves from Draw rail to the top view", rail.includes(`selector: ".tl-rail-draw", absent: '.app[data-rail-draw="1"]'`));
}
expect("the length step marks where the shot's end goes, and the provider step narrows the list before the sign-in button", readFileSync(new URL("../src/studio-tour.jsx", import.meta.url), "utf8").includes('step.id === "length" && !done && <LengthCue') && tourSteps.includes("beacons: PROVIDER_TARGETS") && tourSteps.includes('".agent-login input[type=search]:not(:placeholder-shown)"'));
expect("the card says live how far the visitor has got and adds help once a step drags on", (() => { const tourSrc = readFileSync(new URL("../src/studio-tour.jsx", import.meta.url), "utf8"), help = readFileSync(new URL("../src/tour-step-help.jsx", import.meta.url), "utf8"); return tourSrc.includes("help?.progress?.(now, base.state)") && tourSrc.includes("const STUCK_MS = 15000;") && ["fly", "walk", "dolly", "orbit", "pick", "move", "shot", "look", "lens", "length", "rail", "refine", "play"].every((id) => help.includes(`${id.includes("-") ? `"${id}"` : id}: {`)); })());
expect("the length step is done only at the dashed line, the take's last frame", tourSteps.includes("shot.end >= now.frameCount - 1 - lengthSlack(now.frameCount)"));
expect("every hands-on step has one thing to do and what follows, in plain words", (() => { const words = readFileSync(new URL("../src/tour-step-words.jsx", import.meta.url), "utf8"); return ["fly", "walk", "dolly", "orbit", "pick", "move", '"camera-mode"', "shot", "look", "lens", "aspect", "length", "rail", "refine", "play"].every((id) => words.includes(`\t${id}: {`)) && ["select-shot", "draw-rail", "top-view", "look-through", "press-play"].every((role) => words.includes(`"${role}": {`)) && readFileSync(new URL("../src/studio-tour.jsx", import.meta.url), "utf8").includes("words?.act?.({ walked: record.walked, role }) ?? step.how?.("); })());
expect("the motion demo shows Next only after the motion has played through", (() => { const demo = readFileSync(new URL("../src/demo-tutorial.jsx", import.meta.url), "utf8"); return demo.includes('setState(id === "motion" ? "playing" : "done")') && demo.includes('usePlayedThrough(state === "playing"') && demo.includes('(state === "done" || state === "failed") && <button'); })());
expect("Play needs playback seen through the shot camera, to its end (playback loops), not the press of Play", tourSteps.includes('fromCamera("rail", "play", (now) => now.looking && now.playedThrough)') && readFileSync(new URL("../src/studio-tour.jsx", import.meta.url), "utf8").includes('usePlayedThrough(step.id === "play"'));
expect("lens, aspect and the rail's refinement are judged against the state their step began with", tourSteps.includes("Math.abs(now.fov - base.fov) > 0.5") && tourSteps.includes("now.aspect !== base.aspect") && tourSteps.includes("shot.railShape !== before.railShape"));
process.exit(failures ? 1 : 0);
