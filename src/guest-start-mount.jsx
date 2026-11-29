// The first open's side of the Studio (guest-start.js has the rules). A first open creates the project once, and the
// stage is there. A guest start first asks for a language, then also puts one character on the stage, gives it a
// short walk (a sample motion, so the tutorial's Shot, Rail and Play steps have somebody moving), and shows the
// camera tutorial until it is closed. Any other first open gets the first-step card beside its figure (#1443).
import { useContext, useEffect, useRef, useState } from "react";
import { AppContext, useBus } from "./app-context.js";
import StudioCameraTutorial from "./camera-tutorial.jsx";
import TutorialLanguage from "./camera-tutorial-language.jsx";
import { firstOpen, guestStart, holdFirstOpen } from "./guest-start.js";
import { ko, localeChosen } from "./locale.js";
import { sampleMotionSpec } from "./motion/sample-motions.js";
import { NEW_CHARACTER_MODEL } from "./scenes.js";
import { whenRigReady } from "./rig-ready.js";
import { useStudioShell } from "./shell/studio-shell-context.js";
import { useStarterFigure } from "./starter-figure.js";
import FirstStepCard from "./first-step-card.jsx";
import { firstStepDone, shouldShowFirstStep } from "./first-step.js";

const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

export default function GuestStart() {
	const { run } = useBus(), shell = useStudioShell(), app = useContext(AppContext), started = useRef(false);
	// Every project the user creates starts with one figure (starter-figure.js); the guest walks that one.
	useStarterFigure();
	// What this load is, read once as the Studio mounts (a playground page has its own scene). The Studio stores its
	// still-empty scene 400 ms later, and a guest answers the language question after that: the first open is marked as
	// begun (guest-start.js), so it is still one when the answer comes and after the reload another language makes.
	const [first] = useState(() => {
		const open = !app?.shared?.playgroundMode && firstOpen(), guest = open && guestStart();
		if (open) holdFirstOpen(true);
		return { open, guest };
	});
	const [tutorial, setTutorial] = useState(first.guest);
	const [firstStep, setFirstStep] = useState(() => !firstStepDone());
	// The language comes first: choosing another one reloads the page, and the guest project must not exist yet
	// then, or the reload would resume it with no tutorial. A visitor who chose before goes straight in.
	const [language, setLanguage] = useState(localeChosen);
	useEffect(() => {
		// a guest waits for the language, any other first open starts at once
		const { open, guest } = first;
		if (started.current || !open || (guest && !language)) return;
		started.current = true;
		void (async () => {
			const receipt = await run("project.new", { name: ko("Untitled Project", "제목 없는 프로젝트", "未命名项目") });
			if (!receipt?.ok) return;
			holdFirstOpen(false);
			if (!guest) return;
			if (!app?.storeDomain?.("cast")?.read?.().length) shell?.spawnCharacter?.(NEW_CHARACTER_MODEL, 0, 0);
			// The cast row lands with the add's commit, and the compile needs the rig loaded, which on a first visit is
			// a download. Both are waited for: a walk that misses its moment leaves the camera steps nobody to follow.
			let character = null;
			for (let tries = 0; tries < 120 && !character; tries += 1) { character = app?.storeDomain?.("cast")?.read?.().at(-1) ?? null; if (!character) await pause(250); }
			if (!character) return void console.warn("[cozyclay] guest start: no character to give the walk to");
			// A compile that starts before the rig lands is refused when it does (rig-ready.js, #1430).
			await whenRigReady(character.id);
			for (let tries = 0; tries < 20; tries += 1) {
				const walk = await run("motion.compile", { characterId: character.id, spec: sampleMotionSpec("walk", character), install: true }).catch((error) => ({ ok: false, message: String(error?.message ?? error) }));
				if (walk?.ok) return;
				if (tries === 19) console.warn("[cozyclay] guest start: the sample walk did not install:", walk?.message ?? walk?.code ?? walk);
				await pause(1500);
			}
		})();
	}, [language]); // eslint-disable-line react-hooks/exhaustive-deps -- once, when the language is settled
	if (!tutorial) return firstStep && shouldShowFirstStep({ firstOpen: first.open, guest: first.guest, done: false, castCount: shell?.characters?.length ?? 0 }) ? <FirstStepCard onClose={() => setFirstStep(false)} /> : null;
	return language ? <StudioCameraTutorial onClose={() => setTutorial(false)} /> : <TutorialLanguage onChosen={() => setLanguage(true)} />;
}
