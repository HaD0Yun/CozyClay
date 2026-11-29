// The first-open tour (guest-start-mount.jsx): one card at the top left of the stage that walks a new visitor through
// the Studio in six chapters (studio-tour-steps.jsx): basics on a cube, a building and a motion from the agent, the
// camera, a camera rail, and connecting the agent's model. It has no skip: every step is finished by doing it in the
// real Studio, and the last card's Start closes it. The chapter dots at the card's foot show where the visitor is.
//
// Steps are done when the Studio's own state says so (tourState), read every render against the state when the step
// began. Camera controls come in as cozyclay:nav events, shot and rail as cozyclay:playground-signal, as the camera
// tutorial counted them. Each step's card is a coachmark (tour-coachmark.jsx) pinned to the control it is about.
import { useEffect, useRef, useState } from "react";
import { GestureCue } from "./camera-tutorial-cue.jsx";
import { useViewportHost } from "./camera-tutorial-language.jsx";
import { NAV_KINDS, SIGNAL_KINDS, WALK_KEYS } from "./camera-tutorial-steps.jsx";
import AgentDemo from "./demo-tutorial.jsx";
import { noteGuideOpened, noteGuideStep } from "./guide-telemetry.js";
import { ko } from "./locale.js";
import { useStudioShell } from "./shell/studio-shell-context.js";
import { CHAPTERS, TOUR_STEPS, tourState } from "./studio-tour-steps.jsx";
import Coachmark, { useTarget } from "./tour-coachmark.jsx";
import RailGhost from "./tour-rail-ghost.jsx";
import { RailDotCue } from "./tour-rail-dots.jsx";
import LengthCue from "./tour-length-cue.jsx";
import ObjectCue from "./tour-object-cue.jsx";
import { usePlayedThrough } from "./tour-playback.js";
import { STEP_HELP } from "./tour-step-help.jsx";
import { STEP_WORDS } from "./tour-step-words.jsx";
import "./camera-tutorial.css";
import "./demo-tutorial.css";

// how long a finished step shows its tick before the next one
const ADVANCE_MS = 700;
const CHAPTER_STEPS = Object.fromEntries(CHAPTERS.map((chapter) => [chapter.id, TOUR_STEPS.filter((step) => step.chapter === chapter.id)]));

/** The camera controls and the playground signals, kept for the whole tour (a key pressed early still counts). */
function useTourRecord() {
	const [record, setRecord] = useState(() => ({ nav: new Set(), walked: new Set(), signals: new Set() }));
	useEffect(() => {
		const add = (field, value) => setRecord((current) => (current[field].has(value) ? current : { ...current, [field]: new Set(current[field]).add(value) }));
		const onNav = (event) => {
			const kind = event.detail?.kind;
			if (!NAV_KINDS.has(kind)) return;
			add("nav", kind);
			const key = typeof event.detail?.key === "string" ? event.detail.key.toLowerCase() : null;
			if (kind === "walk" && WALK_KEYS.includes(key)) add("walked", key);
		};
		const onSignal = (event) => { if (SIGNAL_KINDS.has(event.detail?.kind)) add("signals", event.detail.kind); };
		window.addEventListener("cozyclay:nav", onNav);
		window.addEventListener("cozyclay:playground-signal", onSignal);
		return () => {
			window.removeEventListener("cozyclay:nav", onNav);
			window.removeEventListener("cozyclay:playground-signal", onSignal);
		};
	}, []);
	return record;
}

/** Whether an element matching `selector` is on the page, read every 300 ms (Connect a model opening in the Agent
 *  panel changes nothing the shell carries). */
function useShown(selector) {
	const [shown, setShown] = useState(false);
	useEffect(() => {
		const read = () => setShown(Boolean(document.querySelector(selector)));
		read();
		const timer = setInterval(read, 300);
		return () => clearInterval(timer);
	}, [selector]);
	return shown;
}

// how long a step may go unfinished before the card adds its help for when the gesture does not take
const STUCK_MS = 15000;

/** True once the step at `index` has been up STUCK_MS without being done. */
function useStuck(index, done) {
	const [stuckAt, setStuckAt] = useState(-1);
	useEffect(() => {
		if (done) return undefined;
		const timer = setTimeout(() => setStuckAt(index), STUCK_MS);
		return () => clearTimeout(timer);
	}, [index, done]);
	return stuckAt === index && !done;
}

/** Look-through on the .app root: the play step's targets switch on it (Look through first, then Play). */
function useLookingMark(looking) {
	useEffect(() => {
		const app = document.querySelector(".app");
		if (!app) return undefined;
		if (looking) app.dataset.tutorialLooking = "1"; else delete app.dataset.tutorialLooking;
		return () => { delete app.dataset.tutorialLooking; };
	}, [looking]);
}

/** The chapter dots of the card's foot: done, current (long), next. */
function ChapterDots({ at }) {
	return <span className="tour-card-chapters" aria-hidden="true">{CHAPTERS.map((chapter, index) => <i key={chapter.id} data-state={index < at ? "done" : index === at ? "current" : "next"} />)}</span>;
}

export default function StudioTour({ onClose }) {
	const host = useViewportHost(), shell = useStudioShell();
	const record = useTourRecord(), connectOpen = useShown(".agent-login");
	const [index, setIndex] = useState(0);
	const step = TOUR_STEPS[index] ?? TOUR_STEPS[TOUR_STEPS.length - 1];
	const playedThrough = usePlayedThrough(step.id === "play", Boolean(shell?.tlPlaying));
	const now = tourState(shell, { ...record, connectOpen, playedThrough });
	// the state when this step began: a step is judged against it, so a shot that was already there does not count
	const [base, setBase] = useState(() => ({ index, state: now }));
	// a new step takes the state it starts from (React's derived-state pattern); so does a step that began during
	// playback once playback stops, or a scrub would be judged from a frame the playhead has long left
	if (base.index !== index || (base.state.playing && !now.playing)) setBase({ index, state: now });
	const done = Boolean(!step.demo && base.index === index && step.done(now, base.state));

	const placed = useRef(false); // a dev double-run of the effect must not put a second cube down
	useEffect(() => {
		noteGuideOpened("demo");
		// the basics are learnt on one cube in the middle of the stage (the build step replaces it with the cafe)
		if (placed.current || (shell?.sceneObjects ?? []).length) return;
		placed.current = true;
		shell?.runStudioAction?.("object.add", { kind: "cube", name: ko("Cube", "큐브", "立方体"), placement: { x: 0, z: 0 } });
	}, []); // eslint-disable-line react-hooks/exhaustive-deps -- once, as the tour opens
	// a step may set the Studio up as it begins (the refine step brings the rail into view)
	useEffect(() => { step.enter?.(shell); }, [index]); // eslint-disable-line react-hooks/exhaustive-deps -- once per step
	useEffect(() => {
		if (!done) return undefined;
		const timer = setTimeout(() => setIndex((current) => (current === index ? current + 1 : current)), ADVANCE_MS);
		return () => clearTimeout(timer);
	}, [done, index]);
	// guide telemetry counts chapters (1..6), and Start as 7
	const chapterNow = CHAPTERS.findIndex((chapter) => chapter.id === step.chapter);
	useEffect(() => { if (chapterNow > 0) noteGuideStep("demo", chapterNow, CHAPTERS.length + 1); }, [chapterNow]);
	useLookingMark(now.looking);
	const found = useTarget(!done ? step.beacons : null);
	const help = STEP_HELP[step.id], words = STEP_WORDS[step.id], stuck = useStuck(index, done);
	const progress = !done && base.index === index ? help?.progress?.(now, base.state) : null;
	// a target inside a scrolled list (`reveal`: the list, e.g. the provider list's first row) that the list cuts off is
	// scrolled into its middle, again whenever the list changes under it (the visitor typing in its search)
	const reveal = found?.target?.reveal ? found.target : null, revealAt = found?.box?.top;
	useEffect(() => {
		const element = reveal && document.querySelector(reveal.selector), list = element?.closest(reveal.reveal);
		if (!element || !list) return;
		const box = element.getBoundingClientRect(), view = list.getBoundingClientRect();
		if (box.top < view.top || box.bottom > view.bottom) element.scrollIntoView({ block: "center" });
	}, [reveal, revealAt]);

	// Start ends the tour; the stage was already cleared to a new project as the model chapter began
	const start = () => {
		noteGuideStep("demo", CHAPTERS.length + 1, CHAPTERS.length + 1);
		onClose?.();
	};
	const role = found?.target?.role, final = Boolean(step.final?.({ role }));
	const see = words?.see?.({ role }); // a step's words may have no line for a target (the model chapter's install card)
	if (!host) return null;
	const inChapter = CHAPTER_STEPS[step.chapter];
	const cueKind = NAV_KINDS.has(step.kind) ? step.kind : null; // its gesture is drawn at the top of the card
	return (
		<>
			<Coachmark found={found} host={host} stepKey={step.id}>
				<div className="studio-tour" data-testid="studio-tour" data-step={step.id} data-done={done ? 1 : 0} aria-label={ko("Tutorial", "튜토리얼", "教程")} style={{ display: "contents" }}>
					<div className="tour-card-sender">
						<b aria-hidden="true">C</b>{ko("CozyClay guide", "CozyClay 가이드", "CozyClay 向导")}
						<span className="tour-card-count">{`${CHAPTERS[chapterNow].label()} · ${inChapter.indexOf(step) + 1} / ${inChapter.length}`}</span>
					</div>
					<h3 className="tour-card-title">{step.label()}</h3>
					{step.demo ? (
						<AgentDemo key={step.id} id={step.id} onDone={() => setIndex(index + 1)} />
					) : (
						<>
							{cueKind && <div className="tour-card-figure"><GestureCue kind={cueKind} walked={record.walked} leaving={false} onLeft={() => {}} /></div>}
							<p className="tour-card-body">
								{found?.target?.label && <span className="tour-card-where">{found.target.label()}</span>}
								{words?.act?.({ walked: record.walked, role }) ?? step.how?.({ walked: record.walked, role })}
							</p>
							{see && <p className="tour-card-see">{see}</p>}
							{progress && <p className="tour-card-progress" role="status">{progress}</p>}
							{stuck && help?.stuck && <p className="tour-card-help"><b>{ko("Not working?", "잘 안 되나요?", "不太顺利？")}</b> {help.stuck({ role: found?.target?.role })}</p>}
							<footer className="tour-card-foot">
								<ChapterDots at={chapterNow} />
								{final ? <button type="button" className="tour-card-button" onClick={start}>{ko("Finish guide", "가이드 끝내기", "结束向导")}</button>
									: <span className="tour-card-state" data-done={done ? 1 : 0}>{done ? ko("✓ Done", "✓ 완료", "✓ 完成") : ko("Try it in the Studio", "직접 해 보세요", "在 Studio 里试试")}</span>}
							</footer>
						</>
					)}
				</div>
			</Coachmark>
			{found?.target?.role === "top-view" && <RailGhost box={found.box} />}
			{step.id === "refine" && !done && <RailDotCue shell={shell} />}
			{step.id === "pick" && !done && <ObjectCue shell={shell} />}
			{step.id === "length" && !done && <LengthCue shell={shell} />}
		</>
	);
}
