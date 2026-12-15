import { useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";
import { ko } from "./locale.js";
import { PROXY_FIGURE_MODEL } from "./scenes.js";
import { addCharacterEntries } from "./shell/add-character-entries.js";
import { OBJECT_LIBRARY } from "./scene-objects.js";
import { displayObjectLabel } from "./object-catalog.jsx";
import { assetAspect, isImageAssetId, isMeshAssetId, isSupportedMeshType } from "./scene-assets.js";
import { assetKind, formatAssetBytes } from "./asset-shelf.js";
import { assetRecord } from "./scene-asset-cache.js";
import ResourceStatus from "./resource-status.jsx";
import { ContentTile, grabProps } from "./content-tile.jsx";
import SculptShelf from "./sculpt-shelf-tiles.jsx";
import MadeShelfTiles from "./made-shelf-tiles.jsx";
import { logStore } from "./shell/log-store.js";
import { SearchEmpty, watchNoResults } from "./search-friction.js";
import "./asset-pane.css";

/** Casting assets offered in the Content browser's Characters folder: the bodies of Add > Character, labelled as there:
 * the one rig, drawn in the Studio's figure look (the X Bot skeleton), and the capsule figure, which has no FBX. */
const CHARACTER_ASSETS = addCharacterEntries("rig").map(entry => ({ id: entry.model, label: entry.label() }));

function CharacterPreview({ model }) {
	if (model === PROXY_FIGURE_MODEL) {
		return (
			<svg className="asset-card-preview" viewBox="0 0 48 48" aria-hidden="true" data-preview="proxy-figure">
				<circle cx="24" cy="8.5" r="5.5" />
				<rect x="16" y="16" width="16" height="26" rx="8" />
			</svg>
		);
	}
	const yBot = model === "y-bot-tpose";
	return (
		<svg className="asset-card-preview" viewBox="0 0 48 48" aria-hidden="true">
			<circle cx="24" cy="8.5" r="5.5" />
			<path d="M18 15.5 15.5 29h17L30 15.5Z" />
			<path className="preview-limb" d={yBot ? "M18 18 10 25M30 18l8 7" : "M18 18 7 18M30 18h11"} />
			<path className="preview-limb" d="m20 29-4 12m12-12 4 12" />
		</svg>
	);
}

// #570: catalogue objects are drawn as line glyphs on a 24 grid, the same
// stroke family as the shell's icons; the tile tints them on selection.
const OBJECT_GLYPHS = {
	cube: "M12 3.5 19.5 7.75v8.5L12 20.5l-7.5-4.25v-8.5z M4.5 7.75 12 12l7.5-4.25 M12 12v8.5",
	sphere: "M12 4a8 8 0 1 1 0 16 8 8 0 1 1 0-16z M4 12c0 1.66 3.58 3 8 3s8-1.34 8-3",
	capsule: "M8 8a4 4 0 0 1 8 0v8a4 4 0 0 1-8 0z M8 9.5c0 1 1.8 1.6 4 1.6s4-.6 4-1.6",
	cylinder: "M5 7c0-1.38 3.13-2.5 7-2.5s7 1.12 7 2.5-3.13 2.5-7 2.5S5 8.38 5 7z M5 7v10c0 1.38 3.13 2.5 7 2.5s7-1.12 7-2.5V7",
	cone: "M12 3.5 5 17 M12 3.5 19 17 M5 17c0 1.38 3.13 2.5 7 2.5s7-1.12 7-2.5",
	plane: "M12 7.5 21 12l-9 4.5L3 12z",
};


function ObjectPreview({ kind }) {
	const d = OBJECT_GLYPHS[kind] ?? "M5 5h14v14H5z";
	return (
		<svg className="asset-card-preview content-object-glyph" viewBox="0 0 24 24" aria-hidden="true">
			<path d={d} />
		</svg>
	);
}

/** A 3D model has no cheap thumbnail, and loading the file to render one is
 * too costly for the shelf, so every model shows the same isometric cube: like
 * the catalogue glyphs, it reads as "a 3D thing". */
function MeshPreview() {
	const fill = "#b8bec3";
	const common = { fill, stroke: "#d7dde0", strokeWidth: 1.2, strokeLinejoin: "round" };
	return (
		<svg className="asset-card-preview" viewBox="0 0 48 48" aria-hidden="true">
			<path {...common} d="m9 16 15-8 15 8-15 8Z" />
			<path {...common} d="m9 16 15 8v16L9 31Z" opacity=".82" />
			<path {...common} d="m39 16-15 8v16l15-9Z" opacity=".62" />
		</svg>
	);
}

/** Shelf thumbnail edge: enough pixels for a 108 px card on a 2x display. */
const THUMB_WIDTH = 96;

/**
 * id → Promise<{ url, aspect, name } | null>, for the session. Thumbnails are
 * derived data — the bytes are content-addressed, so an id's picture never
 * changes — which makes a module Map the whole cache story: a tab switch or a
 * re-render redraws nothing, and a reload just re-decodes 96 px thumbs.
 */
const thumbCache = new Map();

function loadThumb(id) {
	if (!thumbCache.has(id)) {
		thumbCache.set(id, (async () => {
			const record = await assetRecord(id);
			// A missing record means another tab swept it — undefined, so the
			// card hides. A present record whose bytes fail below resolves null
			// instead, and the card stays visible so it can be deleted.
			if (!record) return undefined;
			// An HDR environment file (hdr- id) is no picture either: it gets the same generic card.
			if (!isImageAssetId(record.id) || isSupportedMeshType(record.type)) {
				// A model is not a picture: decoding it as one would mark every model
				// unreadable in Manage storage. It shows the generic cube card instead.
				return {
					name: record.name,
					bytesLabel: formatAssetBytes(record.bytes.byteLength),
					kind: assetKind(record) === "made" ? "made" : isMeshAssetId(record.id) || isSupportedMeshType(record.type) ? "mesh" : "environment",
					mesh: true,
				};
			}
			const bitmap = await createImageBitmap(new Blob([record.bytes], { type: record.type }), {
				resizeWidth: THUMB_WIDTH,
				resizeQuality: "high",
			});
			const canvas = document.createElement("canvas");
			canvas.width = bitmap.width;
			canvas.height = bitmap.height;
			canvas.getContext("2d").drawImage(bitmap, 0, 0);
			bitmap.close?.();
			return {
				url: canvas.toDataURL(),
				aspect: assetAspect(record) ?? 1,
				name: record.name,
				bytesLabel: formatAssetBytes(record.bytes.byteLength),
				kind: assetKind(record),
			};
		})().catch(() => null));
	}
	return thumbCache.get(id);
}

function StorageAssetRow({ id, onDelete, deleting, usageCount = 0, graphSignature }) {
	const [thumb, setThumb] = useState(null);
	// Capture the graph observed when the explicit confirmation opens. A render
	// caused by a concurrent scene edit must not silently update its authority.
	const [confirmation, setConfirmation] = useState(null);
	const inUse = usageCount > 0;
	useEffect(() => {
		let alive = true;
		loadThumb(id).then((result) => {
			if (alive) setThumb(result ?? undefined);
		});
		return () => {
			alive = false;
		};
	}, [id]);
	// Same rule as the shelf card: a decode failure must stay visible so the
	// one screen whose job is deleting broken assets can actually reach it.
	if (thumb === undefined) return null;
	const failed = thumb === null;
	const mesh = thumb?.mesh === true;
	const name = thumb?.name || (failed ? ko("(unreadable image)", "(읽을 수 없는 이미지)") : mesh ? ko("Untitled model", "이름 없는 모델") : ko("Untitled image", "이름 없는 이미지"));
	const usageLabel = ko(`Used by ${usageCount} scene object${usageCount === 1 ? "" : "s"}`, `장면 오브젝트 ${usageCount}개에서 사용 중`, `被 ${usageCount} 个场景对象使用`);
	const deleteLabel = ko(`Delete ${name} from storage`, `저장 공간에서 ${name} 삭제`, `从存储中删除 ${name}`);
	const confirmationId = `asset-storage-warning-${id}`;
	const kindLabel = thumb?.kind === "made" ? ko("Agent made", "에이전트 제작", "智能体制作") : thumb?.kind === "mesh" ? ko("Model", "모델") : thumb?.kind === "environment" ? ko("HDR environment", "HDR 환경") : thumb?.kind === "matte" ? ko("Matte", "매트") : ko("Image", "이미지");
	return (
		<li className="asset-storage-row">
			{mesh ? (
				<span className="asset-storage-thumb" aria-hidden="true"><MeshPreview /></span>
			) : thumb?.url ? (
				<img className="asset-storage-thumb" src={thumb.url} alt="" />
			) : (
				<span className="asset-storage-thumb asset-card-thumb-skeleton" aria-hidden="true" />
			)}
			<div className="asset-storage-details">
				<strong title={name}>{name}</strong>
				<span>{thumb ? `${kindLabel} · ${thumb.bytesLabel}` : ko("Loading details…", "세부 정보 불러오는 중…")}</span>
				{inUse && <span className="asset-storage-usage">{usageLabel}</span>}
			</div>
			{confirmation ? (
				<div className="asset-storage-confirm">
					<span id={confirmationId} role="alert">{inUse
						? ko(`Permanently delete this image from storage? It is used by ${usageCount} scene object${usageCount === 1 ? "" : "s"} and those objects will lose it.`, `이 이미지를 저장 공간에서 영구히 삭제할까요? 장면 오브젝트 ${usageCount}개가 사용 중이며 그 오브젝트들은 이미지를 잃게 됩니다.`, `要从存储中永久删除此图像吗？它被 ${usageCount} 个场景对象使用，这些对象将失去它。`)
						: ko("Unused by every scene. Delete it?", "모든 씬에서 사용되지 않아요. 삭제할까요?")}</span>
					<button type="button" className="asset-storage-delete" aria-label={deleteLabel} aria-describedby={confirmationId} disabled={deleting} onClick={async () => {
						if (await onDelete(id, inUse ? usageCount : undefined, confirmation.graphSignature)) setConfirmation(null);
					}}>{ko("Delete", "삭제")}</button>
					<button type="button" className="asset-storage-cancel" disabled={deleting} onClick={() => setConfirmation(null)}>{ko("Cancel", "취소")}</button>
				</div>
			) : (
				<button type="button" className="asset-storage-delete" aria-label={deleteLabel} disabled={deleting || !thumb} onClick={() => setConfirmation({ graphSignature })}>
					{deleting ? ko("Deleting…", "삭제 중…") : ko("Delete", "삭제")}
				</button>
			)}
		</li>
	);
}

function StorageManager({ unusedAssetIds, usedAssetIds, usageCounts, graphSignature, trashCount, onDelete, onUndo, deletingAssetId }) {
	const loading = unusedAssetIds === null || usedAssetIds === null;
	const empty = !loading && unusedAssetIds.length === 0 && usedAssetIds.length === 0;
	return (
		<section className="asset-storage-manager" aria-label={ko("Manage storage", "저장 공간 관리")}>
			<div className="asset-storage-head">
				<div>
					<h3>{ko("Manage storage", "저장 공간 관리")}</h3>
					<p>{ko("Review unused and in-use stored images. Deleted images can be restored until this page is reloaded.", "사용하지 않는 이미지와 사용 중인 저장 이미지를 확인하세요. 삭제한 이미지는 이 페이지를 새로 고치기 전까지 복원할 수 있어요.")}</p>
				</div>
				{trashCount > 0 && <button type="button" className="asset-storage-undo" onClick={onUndo}>{ko(`Undo last delete (${trashCount})`, `마지막 삭제 되돌리기 (${trashCount})`, `撤销上次删除 (${trashCount})`)}</button>}
			</div>
			{loading ? (
				<div className="asset-storage-list" aria-busy="true">
					{[0, 1].map((n) => <span className="asset-storage-row asset-storage-row-skeleton" key={n} aria-hidden="true" />)}
				</div>
			) : empty ? (
				<p className="assets-empty">{ko("No stored image assets.", "저장된 이미지 에셋이 없어요.")}</p>
			) : <>
				<section className="asset-storage-section is-unused" aria-labelledby="asset-storage-unused-title">
					<h4 id="asset-storage-unused-title">{ko("Unused", "미사용")}</h4>
					{unusedAssetIds.length === 0 ? (
						<p className="assets-empty">{ko("No unused image assets. Every stored image is still used by a scene.", "사용되지 않는 이미지 에셋이 없어요. 저장된 모든 이미지를 씬에서 사용 중입니다.")}</p>
					) : (
						<ul className="asset-storage-list">
							{unusedAssetIds.map((id) => <StorageAssetRow key={id} id={id} onDelete={onDelete} deleting={deletingAssetId === id} graphSignature={graphSignature} />)}
						</ul>
					)}
				</section>
				<section className="asset-storage-section is-used" aria-labelledby="asset-storage-used-title">
					<h4 id="asset-storage-used-title">{ko("In use", "사용 중")}</h4>
					{usedAssetIds.length === 0 ? (
						<p className="assets-empty">{ko("No stored image assets are used by a scene.", "씬에서 사용하는 저장 이미지 에셋이 없어요.")}</p>
					) : (
						<ul className="asset-storage-list">
							{usedAssetIds.map((id) => <StorageAssetRow key={id} id={id} usageCount={usageCounts.get(id) ?? 0} onDelete={onDelete} deleting={deletingAssetId === id} graphSignature={graphSignature} />)}
						</ul>
					)}
				</section>
			</>}
		</section>
	);
}


function useThumb(id) {
	// null = decoding (skeleton), undefined = record gone, object = ready.
	const [thumb, setThumb] = useState(null);
	useEffect(() => {
		let alive = true;
		loadThumb(id).then((result) => {
			if (alive) setThumb(result ?? undefined);
		});
		return () => {
			alive = false;
		};
	}, [id]);
	return thumb;
}

/** One imported picture. The tile renders immediately as a skeleton and the
 * thumbnail lands when the decode does; the grid never waits on a decode. */
function ImageAssetTile({ id, onAssetGrab, onAssetPlace, selectedKey, onSelect, query }) {
	const thumb = useThumb(id);
	// undefined = another tab swept the record: show nothing. null = the bytes
	// did not decode: the tile MUST stay visible so storage can delete it.
	if (thumb === undefined) return null;
	const label = thumb?.name?.replace(/\.[^.]+$/, "") || ko("Image", "이미지");
	if (!matchesQuery(label, query)) return null;
	const failed = thumb === null;
	const payload = { kind: "image", assetId: id, label, aspect: thumb?.aspect ?? 1, thumb: thumb?.url ?? null };
	const key = `image:${id}`;
	return (
		<ContentTile
			assetKey={key}
			label={label}
			type={failed ? ko("Unreadable", "읽을 수 없음") : ko("Image", "이미지")}
			failed={failed}
			title={failed
				? ko(`${label} — could not decode; delete it from Manage storage`, `${label} — 디코딩할 수 없어요. 저장 공간 관리에서 삭제하세요`, `${label} — 无法解码；请在存储管理中删除`)
				: ko(`Drag ${label} into the scene, or double-click to place it at the origin`, `${label}을(를) 장면으로 끌어 놓거나, 더블클릭해 원점에 놓으세요`, `将 ${label} 拖入场景，或双击放到原点`)}
			preview={thumb
				? <img className="content-tile-img" src={thumb.url} alt="" draggable={false} />
				: <span className="content-tile-skeleton" aria-hidden="true" />}
			selected={selectedKey === key}
			onSelect={onSelect}
			grab={failed ? null : grabProps(onAssetGrab, payload)}
			onPlace={failed ? null : () => onAssetPlace?.(payload)}
		/>
	);
}

function MeshAssetTile({ id, onAssetGrab, onAssetPlace, selectedKey, onSelect, query }) {
	const thumb = useThumb(id);
	if (thumb === undefined) return null;
	const label = thumb?.name?.replace(/\.[^.]+$/, "") || ko("Model", "모델");
	if (!matchesQuery(label, query)) return null;
	const failed = thumb === null;
	const payload = { kind: "mesh", assetId: id, label };
	const key = `mesh:${id}`;
	return (
		<ContentTile
			assetKey={key}
			label={label}
			type={failed ? ko("Unreadable", "읽을 수 없음") : ko("Model", "모델")}
			failed={failed}
			title={failed
				? ko(`${label} — could not read; delete it from Manage storage`, `${label} — 읽을 수 없어요. 저장 공간 관리에서 삭제하세요`, `${label} — 无法读取；请在存储管理中删除`)
				: ko(`Drag ${label} into the scene, or double-click to place it at the origin`, `${label}을(를) 장면으로 끌어 놓거나, 더블클릭해 원점에 놓으세요`, `将 ${label} 拖入场景，或双击放到原点`)}
			preview={failed ? <span className="content-tile-skeleton" aria-hidden="true" /> : <MeshPreview />}
			selected={selectedKey === key}
			onSelect={onSelect}
			grab={failed ? null : grabProps(onAssetGrab, payload)}
			onPlace={failed ? null : () => onAssetPlace?.(payload)}
		/>
	);
}

function CameraPreview() {
	return (
		<svg className="asset-card-preview content-glyph is-camera" viewBox="0 0 48 48" aria-hidden="true">
			<rect x="7" y="16" width="24" height="18" rx="3" />
			<path d="m31 22 10-5v16l-10-5Z" />
			<circle cx="14" cy="11" r="4" />
			<circle cx="24" cy="11" r="4" />
		</svg>
	);
}

function matchesQuery(label, query) {
	return !query || String(label).toLowerCase().includes(query);
}

/** Folder ids in display order. Basic Shapes holds the object catalogue's
 * primitives; Props holds what the user imported. */
const FOLDERS = [
	{ id: "basic", label: () => ko("Basic Shapes", "기본 도형") }, { id: "characters", label: () => ko("Characters", "인물") },
	{ id: "props", label: () => ko("Props", "소품") },
	{ id: "cameras", label: () => ko("Cameras", "카메라") },
	{ id: "sculpts", label: () => ko("Sculpts", "조형물", "雕塑") },
];

function catalogueTile(entry, props) {
	const label = displayObjectLabel(entry.label);
	const key = `object:${entry.kind}`;
	const payload = { kind: "object", objectKind: entry.kind, label, color: entry.color };
	return (
		<ContentTile
			key={key}
			assetKey={key}
			label={label}
			type={ko("Shape", "도형")}
			title={ko(`Drag ${entry.label} into the scene, or double-click to place it at the origin`, `${entry.label}을(를) 장면으로 끌어 놓거나, 더블클릭해 원점에 놓으세요`, `将 ${entry.label} 拖入场景，或双击放到原点`)}
			preview={<ObjectPreview kind={entry.kind} color={entry.color} />}
			selected={props.selectedKey === key}
			onSelect={props.onSelect}
			grab={grabProps(props.onAssetGrab, payload)}
			onPlace={() => props.onAssetPlace?.(payload)}
		/>
	);
}

const EmptyNote = ({ children }) => <p className="content-empty">{children}</p>;

// Asynchronous imports finish independently. Only report an empty search when
// none of the visible sections has a tile after the search settles.
function AssetGrid({ query, ...props }) {
	const empty = useRef(null);
	useEffect(() => watchNoResults("assets", query, () => empty.current?.getClientRects().length), [query]);
	return (
		<div className="content-all" data-testid="content-all">
			{FOLDERS.map(({ id, label }) => (
				<section key={id} className="content-all-section" data-folder={id} aria-label={label()}>
					<h3 className="content-all-head">{label()}</h3>
					<FolderGrid folder={id} query={query} {...props} />
				</section>
			))}
			{query && <p ref={empty} className="content-empty content-all-none">{ko("Nothing matches this search.", "검색 결과가 없어요.")}</p>}
		</div>
	);
}

function FolderGrid({ folder, query, ...props }) {
	const { imageAssetIds, meshAssetIds, shots = [], onShotOpen, selectedKey, onSelect } = props;
	let tiles = [];
	if (folder === "sculpts") return <SculptShelf query={query} {...props} />;
	if (folder === "basic") {
		tiles = OBJECT_LIBRARY
			.filter((entry) => entry.group === "Primitives" && matchesQuery(displayObjectLabel(entry.label), query))
			.map((entry) => catalogueTile(entry, props));
	} else if (folder === "characters") {
		tiles = CHARACTER_ASSETS.filter((asset) => matchesQuery(asset.label, query)).map((asset) => {
			const key = `character:${asset.id}`;
			const payload = { kind: "character", id: asset.id, label: asset.label };
			return (
				<ContentTile
					key={key}
					assetKey={key}
					label={asset.label}
					type={ko("Character", "인물")}
					title={ko(`Drag ${asset.label} into the scene, or double-click to place it at the origin`, `${asset.label}을(를) 장면으로 끌어 놓거나, 더블클릭해 원점에 놓으세요`, `将 ${asset.label} 拖入场景，或双击放到原点`)}
					preview={<CharacterPreview model={asset.id} />}
					selected={selectedKey === key}
					onSelect={onSelect}
					grab={grabProps(props.onAssetGrab, payload)}
					onPlace={() => props.onAssetPlace?.(payload)}
				/>
			);
		});
	} else if (folder === "props") {
		if (imageAssetIds === null || meshAssetIds === null) {
			tiles = [0, 1, 2].map((n) => (
				<span className="content-tile is-loading" key={`loading-${n}`} aria-hidden="true">
					<span className="content-tile-thumb"><span className="content-tile-skeleton" /></span>
				</span>
			));
		} else {
			tiles = [
				...imageAssetIds.map((id) => <ImageAssetTile key={`image:${id}`} id={id} query={query} {...props} />),
				...meshAssetIds.map((id) => <MeshAssetTile key={`mesh:${id}`} id={id} query={query} {...props} />),
				<MadeShelfTiles key="made" query={query} {...props} />,
			];
		}
	} else if (folder === "cameras") {
		tiles = shots.filter((shot) => matchesQuery(shot.name ?? shot.id, query)).map((shot) => {
			const key = `shot:${shot.id}`;
			const label = shot.name || shot.id;
			return (
				<ContentTile
					key={key}
					assetKey={key}
					label={label}
					type={ko("Camera", "카메라")}
					title={ko(`${label} — double-click to open it in Camera mode`, `${label} — 더블클릭해 카메라 모드로 열기`, `${label} — 双击以在相机模式中打开`)}
					preview={<CameraPreview />}
					selected={selectedKey === key}
					onSelect={onSelect}
					onPlace={onShotOpen ? () => onShotOpen(shot.id) : null}
				/>
			);
		});
	}
	return <div className="content-grid" role="list">{tiles}</div>;
}

const LOG_KIND_LABEL = {
	toast: () => ko("Note", "알림"),
	export: () => ko("Export", "내보내기"),
	info: () => ko("Info", "정보"),
};

function formatLogTime(at) {
	const date = new Date(at);
	return [date.getHours(), date.getMinutes(), date.getSeconds()].map((n) => String(n).padStart(2, "0")).join(":");
}

/** The Log tab: every session event the log store collected, newest last,
 * pinned to the bottom while new events arrive. */
function LogView({ query }) {
	const entries = useSyncExternalStore(logStore.subscribe, logStore.getEntries, logStore.getEntries);
	const listRef = useRef(null);
	const visible = query ? entries.filter((entry) => entry.text.toLowerCase().includes(query)) : entries;
	useLayoutEffect(() => {
		const list = listRef.current;
		if (list) list.scrollTop = list.scrollHeight;
	}, [visible.length, visible[visible.length - 1]?.text]);
	if (!entries.length) return <EmptyNote>{ko("No notices or exports yet.", "아직 알림이나 내보내기 기록이 없어요.")}</EmptyNote>;
	if (!visible.length) return <SearchEmpty surface="assets" query={query}><EmptyNote>{ko("Nothing matches this search.", "검색 결과가 없어요.")}</EmptyNote></SearchEmpty>;
	return (
		<ol className="content-log" ref={listRef} data-testid="content-log" aria-live="polite">
			{visible.map((entry) => (
				<li className="content-log-row" key={entry.id} data-kind={entry.kind} data-testid="content-log-entry">
					<time className="content-log-time" dateTime={new Date(entry.at).toISOString()}>{formatLogTime(entry.at)}</time>
					<span className="content-log-kind">{(LOG_KIND_LABEL[entry.kind] ?? LOG_KIND_LABEL.info)()}</span>
					<span className="content-log-text" title={entry.text}>{entry.text}</span>
				</li>
			))}
		</ol>
	);
}

// The dock owns tab visibility so it can suspend asset scans while hidden.
export default function AssetPane({
	onAssetGrab, onAssetPlace, imageAssetIds, meshAssetIds = null, manageStorage, onManageStorageToggle,
	unusedAssetIds, usedAssetIds, usageCounts, graphSignature, trashCount, onDeleteUnusedAsset, onUndoDelete,
	deletingAssetId, resourceManifest, shots, onShotOpen,
	tab = "content", onTabChange,
}) {
	const [search, setSearch] = useState("");
	const [selectedKey, setSelectedKey] = useState(null);
	const query = search.trim().toLowerCase();
	return (
		<section className="content-browser" data-testid="content-browser" aria-label={ko("Content", "콘텐츠")}>
			<header className="content-head">
				<div className="content-tabs" role="tablist" aria-label={ko("Content and Log", "콘텐츠와 로그")}>
					<button type="button" role="tab" data-testid="content-tab-content" aria-selected={tab === "content"} onClick={() => onTabChange("content")}>{ko("Content", "콘텐츠")}</button>
					<button type="button" role="tab" data-testid="content-tab-log" aria-selected={tab === "log"} onClick={() => onTabChange("log")}>{ko("Log", "로그")}</button>
				</div>
				{tab === "content" && <button type="button" className="content-storage-toggle" data-testid="content-storage-toggle"
					aria-pressed={!!manageStorage}
					onClick={() => { setSelectedKey(null); onManageStorageToggle(); }}>
					{manageStorage ? ko("Back to content", "콘텐츠로") : ko("Manage storage", "저장 공간 관리")}
				</button>}
				<input
					type="search"
					className="content-search"
					data-testid="content-search"
					value={search}
					placeholder={tab === "content" ? ko("Search objects", "오브젝트 검색") : ko("Search", "검색")}
					aria-label={tab === "content" ? ko("Search objects", "오브젝트 검색") : ko("Search the log", "로그 검색")}
					onChange={(event) => setSearch(event.target.value)}
				/>
			</header>
			{tab === "log" ? (
				<div className="content-body is-log"><LogView query={query} /></div>
			) : (
				<div className="content-body">
					<div className="content-main">
						{resourceManifest?.items?.length ? <ResourceStatus manifest={resourceManifest} compact /> : null}
						{manageStorage ? (
							<StorageManager unusedAssetIds={unusedAssetIds} usedAssetIds={usedAssetIds} usageCounts={usageCounts} graphSignature={graphSignature} trashCount={trashCount} onDelete={onDeleteUnusedAsset} onUndo={onUndoDelete} deletingAssetId={deletingAssetId} />
						) : (
							<AssetGrid
								query={query}
								onAssetGrab={onAssetGrab}
								onAssetPlace={onAssetPlace}
								imageAssetIds={imageAssetIds}
								meshAssetIds={meshAssetIds}
								shots={shots}
								onShotOpen={onShotOpen}
								selectedKey={selectedKey}
								onSelect={setSelectedKey}
							/>
						)}
					</div>
					{!manageStorage && <p className="content-hint">{ko("Drag into the scene to place", "장면으로 끌어 놓으세요")}</p>}
				</div>
			)}
		</section>
	);
}
