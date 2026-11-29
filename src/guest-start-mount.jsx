// The first open's side of the Studio (guest-start.js has the rules). A first open asks for a language, creates the
// project once, then runs the tour (studio-tour.jsx): look around, ask the agent (stored results played into the new
// project), place, animate and shoot. That is every first open, hosted or installed.
import { useContext, useEffect, useRef, useState } from "react";
import { AppContext, useBus } from "./app-context.js";
import TutorialLanguage from "./camera-tutorial-language.jsx";
import { firstOpen, holdFirstOpen } from "./guest-start.js";
import { ko, localeChosen } from "./locale.js";
import StudioTour from "./studio-tour.jsx";

export default function GuestStart() {
	const { run } = useBus(), app = useContext(AppContext), started = useRef(false);
	// What this load is, read once as the Studio mounts (a playground page has its own scene). The Studio stores its
	// still-empty scene 400 ms later, and the visitor answers the language question after that: the first open is
	// marked as begun (guest-start.js), so it is still one when the answer comes and after the reload another language makes.
	const [first] = useState(() => {
		const open = !app?.shared?.playgroundMode && firstOpen();
		if (open) holdFirstOpen(true);
		return { open };
	});
	// "tour" | null (closed); the language question comes before it
	const [tutorial, setTutorial] = useState(first.open ? "tour" : null);
	// The language comes first: choosing another one reloads the page, and the project must not exist yet then, or the
	// reload would resume it with no tutorial. A visitor who chose before goes straight in.
	const [language, setLanguage] = useState(localeChosen);
	const [ready, setReady] = useState(false);
	useEffect(() => {
		if (started.current || !first.open || !language) return;
		started.current = true;
		void (async () => {
			const receipt = await run("project.new", { name: ko("Untitled Project", "제목 없는 프로젝트", "未命名项目") });
			if (!receipt?.ok) return setTutorial(null);
			holdFirstOpen(false);
			setReady(true);
		})();
	}, [language]); // eslint-disable-line react-hooks/exhaustive-deps -- once, when the language is settled
	if (!tutorial) return null;
	if (!language) return <TutorialLanguage onChosen={() => setLanguage(true)} />;
	if (!ready) return null;
	return <StudioTour onClose={() => setTutorial(null)} />;
}
