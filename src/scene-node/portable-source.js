import { ko } from "../locale.js";
import { sourceDigest } from "../project-source.js";

function invalid() {
	return new Error(ko("The saved scene and its module do not match.", "저장된 장면과 원본 코드가 일치하지 않아요.", "保存的场景与模块不匹配。"));
}

function missing() {
	return new Error(ko("Open the original scene module first. This project has no matching source.",
		"프로젝트와 일치하는 원본 장면 파일을 먼저 열어 주세요.", "请先打开与项目匹配的原始场景模块。"));
}

// A copied scene can have an ordinary scene ID and still reference source
// roots. Conversely, a module with only a sky or lights has no editable roots.
export function programFor(document, program) {
	const ids = new Set(program?.roots.map(root => root.id));
	let needed = false;
	for (const scene of document.scenes) {
		if (scene.id.startsWith("source-")) {
			if (scene.id !== program?.id) throw missing();
			needed = true;
		}
		for (const object of scene.objects ?? []) {
			const ref = object.sourceRoot ?? object.id;
			if (object.renderer !== "empty" || !ref.startsWith("three-")) continue;
			if (!ids.has(ref)) throw missing();
			needed = true;
		}
	}
	return needed ? program : undefined;
}

function sameRoots(a, b) {
	if (a.id !== b.id || a.roots.length !== b.roots.length) return false;
	const names = new Map(a.roots.map(row => [row.id, row.name]));
	return b.roots.every(row => names.get(row.id) === row.name);
}

function approve(message) {
	if (!window.confirm(message)) throw new DOMException("Cancelled", "AbortError");
}

// A checksum detects a broken file. It is not an authorization to execute
// code. Only the exact already-running module may bypass the trust prompt.
export async function resolveProjectSource(opened, live, instantiate) {
	const saved = opened.project.sceneSource;
	const program = programFor(opened.document, saved ?? live.program);
	if (!program) {
		if (saved) throw invalid();
		return live;
	}
	if (!saved) {
		approve(ko("This older file has no scene code. Open a copy using the current module? Its geometry may differ.",
			"이전 파일에는 장면 코드가 없어요. 현재 코드로 복사본을 열까요? 모양이 다를 수 있어요.",
			"旧项目不含场景代码。使用当前模块打开副本？几何形状可能不同。"));
		opened.handle = null;
		return live;
	}
	if (await sourceDigest(saved.code) !== saved.sha256) throw invalid();
	if (saved.code === live.program.code) {
		if (sameRoots(saved, live.program)) return live;
	} else approve(ko("This project contains JavaScript that will run in the editor. Only open it if you trust its author. Run the code?",
		"프로젝트의 자바스크립트가 편집기에서 실행됩니다. 작성자를 신뢰하는 경우에만 여세요. 코드를 실행할까요?",
		"项目中的 JavaScript 将在编辑器中运行。请仅在信任作者时打开。运行代码？"));
	const restored = await instantiate(saved);
	if (!sameRoots(saved, restored.identities)) {
		restored.dispose();
		throw invalid();
	}
	return restored;
}
