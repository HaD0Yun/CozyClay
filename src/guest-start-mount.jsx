// The first open's side of the Studio (guest-start.js has the rules). A first open creates the project once, and the
// stage is there. A guest start first asks for a language, then runs the tour (studio-tour.jsx): look around, ask the
// agent (stored results played into the new project), shoot it and connect a model. Any other first open gets the
// first-step card beside its figure (#1443).
import { useContext, useEffect, useRef, useState } from "react";
import { AppContext, useBus } from "./app-context.js";
import TutorialLanguage from "./camera-tutorial-language.jsx";
import { firstOpen, guestStart, holdFirstOpen } from "./guest-start.js";
import { ko, localeChosen } from "./locale.js";
import { useStudioShell } from "./shell/studio-shell-context.js";
import { useStarterFigure } from "./starter-figure.js";
import FirstStepCard from "./first-step-card.jsx";
import { firstStepDone, shouldShowFirstStep } from "./first-step.js";
import StudioTour from "./studio-tour.jsx";

export default function GuestStart() {
	const { run } = useBus(), shell = useStudioShell(), app = useContext(AppContext), started = useRef(false), tourStage = useRef(false);
	// Every project the user creates starts with one figure (starter-figure.js), except the guest's first one: the tour
	// puts its own cube there, then the cafe (a figure would stand in the cube).
	useStarterFigure(tourStage);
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
	const [ready, setReady] = useState(false);
	useEffect(() => {
		// a guest waits for the language, any other first open starts at once
		const { open, guest } = first;
		if (started.current || !open || (guest && !language)) return;
		started.current = true;
		tourStage.current = guest;
		void (async () => {
			const receipt = await run("project.new", { name: ko("Untitled Project", "제목 없는 프로젝트", "未命名项目") });
			if (!receipt?.ok) return setTutorial(false);
			holdFirstOpen(false);
			setReady(true);
		})();
	}, [language]); // eslint-disable-line react-hooks/exhaustive-deps -- once, when the language is settled
	if (!tutorial) return firstStep && shouldShowFirstStep({ firstOpen: first.open, guest: first.guest, done: false, castCount: shell?.characters?.length ?? 0 }) ? <FirstStepCard onClose={() => setFirstStep(false)} /> : null;
	if (!language) return <TutorialLanguage onChosen={() => setLanguage(true)} />;
	if (!ready) return null;
	return <StudioTour onClose={() => setTutorial(false)} />;
}
