// The tour's two agent steps (studio-tour.jsx, chapter "agent"): what a prompt does, shown with results made
// beforehand by the Studio's own agent and stored in public/tutorial/. Nothing here calls a
// model: the visitor drags the photo into the Agent box (demo-tutorial-composer.jsx lays a stand-in over it), the
// prompt is typed there, the visitor presses its Send, and the stored result plays into the real scene, so the visitor
// keeps working on what the agent made. Both results are one project, cafe.cclayproject: the scene after the photo
// prompt and then the motion prompt.
//
//   photo   a photo and one sentence -> the cafe in 3D (the project's objects, grown into the scene part by part)
//   motion  one sentence -> a person opens the door, comes out and rides off on the bicycle (the whole project opens,
//           with its person and take, and plays from the front; it has no shot, the visitor adds the camera next)
import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import ComposerStage, { usePhotoDrag } from "./demo-tutorial-composer.jsx";
import { ko } from "./locale.js";
import { useStudioShell } from "./shell/studio-shell-context.js";
import { usePlayedThrough } from "./tour-playback.js";
import "./demo-tutorial.css";

const BASE = `${import.meta.env.BASE_URL ?? "/"}tutorial/`.replace(/\/+tutorial/, "/tutorial");
// straight at the cafe's front, far enough back for the roof and the bicycle (the building stands at the origin, 7 m tall)
const CAFE_VIEW = { position: { x: 0, y: 3.2, z: 15 }, target: { x: 0, y: 3, z: 0 } };
// the stored result of both prompts (a project file, same-origin, so project.openStarter can open it)
const PROJECT = "cafe.cclayproject";
const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const fetchJson = (name) => fetch(`${BASE}${name}`).then((response) => (response.ok ? response.json() : Promise.reject(new Error(`${name}: ${response.status}`))));

const DEMOS = {
	photo: {
		say: () => ko("Drop in a photo and say what to build. The agent builds it on the stage.",
			"사진을 넣고 무엇을 만들지 말하면, 에이전트가 무대에 그대로 지어 줍니다.",
			"放入一张照片并说出要做什么，智能体就会在舞台上搭出来。"),
		image: "cafe.jpg",
		prompt: () => ko("Build the building in this photo in 3D: same shape and colours, with the sign, the plants and the bicycle.",
			"이 사진의 건물을 3D로 만들어 줘. 모양과 색은 그대로, 간판·화분·자전거까지.",
			"把这张照片里的建筑做成 3D：形状和颜色一样，招牌、盆栽和自行车也要。"),
	},
	motion: {
		say: () => ko("Describe what a person does. The agent writes the motion, and the door and the bicycle move with it.",
			"사람이 무엇을 하는지 말하면, 에이전트가 동작을 만들고 문과 자전거도 그에 맞게 움직입니다.",
			"描述人物要做什么，智能体会写出动作，门和自行车也会跟着动。"),
		prompt: () => ko("The person opens the door, walks out, closes it, gets on the bicycle and rides out of the frame.",
			"사람이 문을 열고 걸어 나와 문을 닫은 뒤, 자전거를 타고 화면 밖으로 달려 나가게 해 줘.",
			"人物打开门走出来，把门关上，骑上自行车驶出画面。"),
	},
};

/** The cafe, grown into the scene: the ground first, then the building a few parts at a time, then the rest. */
async function buildCafe(run, isLive) {
	const scene = (await fetchJson(PROJECT)).scenes?.scenes?.[0] ?? {};
	const objects = scene.objects ?? [];
	const ground = objects.filter((o) => o.renderer !== "sculpt" && o.renderer !== "text");
	// the building is the sculpt with the most parts; it grows a few parts at a time
	const building = objects.filter((o) => o.renderer === "sculpt").sort((a, b) => (b.recipe?.parts?.length ?? 0) - (a.recipe?.parts?.length ?? 0))[0] ?? null;
	const rest = objects.filter((o) => !ground.includes(o) && o !== building);
	if (scene.stage) await run("stage.set", pickStage(scene.stage));
	const shown = [...ground];
	await run("objects.replace", { objects: shown });
	if (building) {
		const parts = building.recipe.parts;
		for (let count = 2; isLive() && count < parts.length + 2; count += 2) {
			const partial = { ...building, recipe: { ...building.recipe, parts: parts.slice(0, count) } };
			await run("objects.replace", { objects: [...shown, partial] });
			await pause(140);
		}
		shown.push(building);
	}
	for (const object of rest) {
		if (!isLive()) break;
		shown.push(object);
		await run("objects.replace", { objects: shown });
		await pause(260);
	}
	await run("objects.replace", { objects }); // the whole build, whatever was cut short
	await run("view.select", { selection: null }); // the last part added would stay picked, with its panels open
}

/** The parts of the saved stage the build's look depends on (sky, light, floor). */
function pickStage(stage) {
	const out = {};
	for (const key of ["lighting", "environment", "floor", "style", "keyLight"]) if (stage[key] !== undefined) out[key] = stage[key];
	return out;
}

/** The prompt, typed into the card a few characters at a time; the whole prompt once `active` ends. */
function useTyped(text, active) {
	const [typed, setTyped] = useState({ text: null, count: 0 });
	useEffect(() => {
		if (!active || !text) return undefined;
		const step = Math.max(1, Math.ceil(text.length / 60)); // about two seconds, whatever the length
		let count = 0;
		const timer = setInterval(() => {
			count = Math.min(text.length, count + step);
			setTyped({ text, count });
			if (count >= text.length) clearInterval(timer);
		}, 33);
		return () => clearInterval(timer);
	}, [text, active]);
	if (!active) return text ?? "";
	return typed.text === text ? text.slice(0, typed.count) : "";
}

/**
 * One agent step's card body: the photo to drag (photo step), the stand-in over the Agent box, a status line, and
 * Next once the stored result has played. id: "photo" | "motion"; onDone: Next was pressed.
 */
export default function AgentDemo({ id, onDone }) {
	const shell = useStudioShell();
	const demo = DEMOS[id];
	// attach | typing | ready | making | playing (the motion, until it has played through) | done | failed
	const [state, setState] = useState(demo.image ? "attach" : "typing");
	const live = useRef(0);
	const prompt = demo.prompt();
	const typed = useTyped(prompt, state === "typing");
	// Next comes once the motion has played to its end: the visitor sees the whole take before the camera chapter
	const playedThrough = usePlayedThrough(state === "playing", Boolean(shell?.tlPlaying));
	if (state === "playing" && playedThrough) setState("done");
	useEffect(() => { shell?.setAgentCollapsed?.(false); return () => { live.current += 1; }; }, []); // eslint-disable-line react-hooks/exhaustive-deps -- once: the Agent box is where the prompt goes
	useEffect(() => {
		if (state !== "typing") return undefined;
		const timer = setTimeout(() => setState("ready"), Math.min(2400, prompt.length * 33) + 300);
		return () => clearTimeout(timer);
	}, [state, prompt]);

	const attach = () => setState((current) => (current === "attach" ? "typing" : current));
	const { start: grab, drag } = usePhotoDrag(attach);
	const send = async () => {
		const token = ++live.current, isLive = () => live.current === token;
		setState("making");
		const run = (action, args) => shell?.runStudioAction?.(action, args);
		try {
			if (id === "photo") {
				shell?.aimEditor?.(CAFE_VIEW.position, CAFE_VIEW.target);
				await buildCafe(run, isLive);
			} else {
				const opened = await run("project.openStarter", { id: `${BASE}${PROJECT}`, source: "launch", name: ko("My first scene", "나의 첫 장면", "我的第一个场景") });
				if (!opened?.ok) throw new Error(opened?.message ?? "the tutorial project did not open");
				await pause(400); // the opened project puts its own view back first (workspace restore)
				if (!isLive()) return;
				// only the motion is the agent's: there is no shot yet, the camera chapter has the visitor add one
				shell?.aimEditor?.(CAFE_VIEW.position, CAFE_VIEW.target);
				shell?.setTlFrame?.(0);
				shell?.setTlPlaying?.(true);
			}
			if (isLive()) setState(id === "motion" ? "playing" : "done");
		} catch (error) {
			console.warn("[cozyclay] tutorial step did not play:", error);
			if (isLive()) setState("failed");
		}
	};
	// after the motion the hands-on chapters start: playback stops and the free camera comes back in front of the cafe
	const finish = () => {
		// the playhead goes back to the start, where the next step's new shot begins
		if (id === "motion") { shell?.setTlPlaying?.(false); shell?.setTlFrame?.(0); shell?.aimEditor?.(CAFE_VIEW.position, CAFE_VIEW.target); }
		onDone?.();
	};
	const photo = demo.image ? `${BASE}${demo.image}` : null;
	// the visitor has done basics on a cube; this card says what the agent chapters are, and that nothing is sent anywhere
	const say = state === "attach" ? ko("Now the agent: you say what you want and it makes it. This is a stored example, so nothing is sent. Drag the photo into the Agent box at the bottom right (or click it).",
		"이제 에이전트입니다. 원하는 것을 말하면 에이전트가 만들어 줍니다. 미리 만들어 둔 예시라 아무것도 전송되지 않습니다. 사진을 오른쪽 아래 에이전트 입력칸으로 끌어다 놓으세요(클릭해도 됩니다).",
		"现在是智能体：说出你想要的，它就会做出来。这是预先存好的示例，不会发送任何内容。把照片拖进右下角的智能体输入框（点一下也行）。")
		: state === "typing" || state === "ready" ? ko("The request is written into the Agent box. What you write there for the agent is called a prompt.", "에이전트 입력칸에 요청이 적혔습니다. 이렇게 에이전트에게 쓰는 글을 프롬프트라고 합니다.", "请求已经写进智能体输入框。写给智能体的这段话叫作提示（prompt）。")
		: demo.say();
	return (
		<>
			<p className="demo-tutorial-say">{say}</p>
			{state === "attach" && (
				<button type="button" className="demo-tutorial-tray" data-dragging={drag ? 1 : 0} onPointerDown={grab}
					title={ko("Drag into the Agent box, or click", "에이전트 칸으로 끌거나 클릭", "拖进智能体输入框，或点击")}>
					<img src={photo} alt="" draggable={false} />
				</button>
			)}
			{drag && createPortal(<img className="demo-tutorial-ghost" src={photo} alt="" style={{ left: drag.x, top: drag.y }} />, document.body)}
			<ComposerStage state={state} photo={photo} text={state === "typing" ? typed : prompt} hot={Boolean(drag?.hot)} onSend={send} />
			<footer className="demo-tutorial-foot">
				<span className="demo-tutorial-status" role="status">
					{state === "ready" && ko("Press the blue ↑ (Send) at the right of the Agent box.", "에이전트 입력칸 오른쪽의 파란 ↑(보내기)를 누르세요.", "点击智能体输入框右边的蓝色 ↑（发送）。")}
					{state === "making" && ko("The agent is building…", "에이전트가 만드는 중…", "智能体正在制作…")}
					{state === "playing" && ko("Playing the motion the agent made…", "에이전트가 만든 모션을 재생하는 중…", "正在播放智能体做的动作…")}
					{state === "done" && ko("Made by the agent from that prompt. Look around if you like, then press Next.", "이 프롬프트로 에이전트가 만든 결과입니다. 둘러본 뒤 다음을 누르세요.", "这是智能体根据这句提示做出的结果。可以先四处看看，再点下一步。")}
					{state === "failed" && ko("This example did not load.", "예시를 불러오지 못했습니다.", "示例没有加载出来。")}
				</span>
				{(state === "done" || state === "failed") && <button type="button" className="demo-tutorial-next" onClick={finish}>{ko("Next", "다음", "下一步")}</button>}
			</footer>
		</>
	);
}
