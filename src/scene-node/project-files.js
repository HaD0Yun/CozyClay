import { normalizeObjectList } from "../scene-objects.js";
import { migrateScenesDocument, readSceneDocument } from "../scenes.js";
import { animationCopyOfStoryboard, createProjectDocument, downloadProjectFallback, hasFileSystemAccess,
	pickProjectFileForSave, readProjectDocument, rememberRecentProject, writeProjectFile } from "../project.js";
import { resourceManifest } from "../project-resources.js";
import { projectSummary } from "../project-summary.js";
import { openAssetDb, getAsset, referencedAssetIds } from "../scene-assets.js";
import { createShotAuthoringDocument, readShotAuthoringDocument } from "../shot-authoring.js";
import { ko } from "../locale.js";
import { programFor } from "./portable-source.js";

// A repaired or storyboard project opens as a copy. Its next save must ask
// for a destination instead of overwriting the author's original file.
export function decodeProject({ file, handle = null }) {
	const result = readProjectDocument(file.text);
	if (!result.ok) throw new Error(ko("Invalid project", "프로젝트 파일을 읽을 수 없어요", "无法读取项目") + " · " + result.reason);
	const project = result.project.wasStoryboard ? animationCopyOfStoryboard(result.project) : result.project;
	const checked = readSceneDocument(JSON.stringify(project.scenesDocument));
	if (!["valid", "migrated"].includes(checked.status) || checked.dropped) throw new Error(ko("Invalid scene", "장면을 열 수 없어요", "场景无效"));
	const document = migrateScenesDocument(checked.document);
	for (const scene of document.scenes) {
		const { objects, dropped } = normalizeObjectList(scene.objects);
		if (dropped) throw new Error(ko("Invalid project objects", "복원할 수 없는 오브젝트가 있어요", "项目中有无法恢复的对象"));
		scene.objects = objects;
		if (scene.shotDocument != null) {
			const { state } = readShotAuthoringDocument(scene.shotDocument);
			if (!state) throw new Error(ko("Unsupported camera timeline", "지원하지 않는 카메라 타임라인이에요", "不支持的相机时间轴"));
			scene.shotDocument = createShotAuthoringDocument(state);
		}
	}
	return { project, document, handle: result.project.wasStoryboard || result.problems.length ? null : handle };
}

async function collect(project, scenesDocument, workspaceLayout) {
	const ids = referencedAssetIds(scenesDocument.scenes);
	// Keep any opaque workflow assets that came with an older project. The
	// project writer filters this list to exactly the referenced records.
	const assets = new Map((project.assets ?? []).map(record => [record.id, record]));
	if (ids.size) {
		const db = await openAssetDb();
		try {
			await Promise.all([...ids].map(async id => {
				const record = await getAsset(db, id);
				if (record) assets.set(id, record);
			}));
		} finally { db.close(); }
	}
	return { ...project, scenesDocument, workspaceLayout, savedAt: Date.now(), assets: [...assets.values()] };
}

// The snapshot is fixed before the native dialog opens. Subsequent edits
// remain dirty even if the user keeps the picker open for a long time.
export async function saveProject(project, snapshot, layout, handle, setManifest, program = project.sceneSource) {
	const sceneSource = programFor(snapshot, program);
	const target = handle ?? (hasFileSystemAccess() ? await pickProjectFileForSave(project.name) : null);
	const input = await collect({ ...project, sceneSource }, snapshot, layout);
	const manifest = resourceManifest(input);
	setManifest(manifest);
	if (manifest.missing.length) throw new Error(ko("Missing project assets", "프로젝트에 누락된 에셋이 있어요", "项目资源缺失"));
	const name = target?.name?.replace(/\.cclayproject$/i, "") || project.name;
	const serialized = JSON.stringify(createProjectDocument({ ...input, name }));
	if (target) {
		await writeProjectFile(target, serialized);
		await rememberRecentProject(target, name, projectSummary(input));
	} else downloadProjectFallback(serialized, name);
	return { name, target };
}
