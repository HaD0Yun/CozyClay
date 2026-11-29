// The made cards (made-shelf.js) as tiles in the Content pane's Props folder, after the sculpt shelf's tiles
// (sculpt-shelf-tiles.jsx): one tile per card, dragged into the scene or double-clicked to place a copy at the
// origin (asset-drop.js, kind "made"). A selected card can be exported as `.cozymade.json` or deleted with the
// sculpt shelf's confirm row. The tiles render inside the folder's grid next to the image and mesh tiles.
import { useEffect, useState, useSyncExternalStore } from "react";
import { ko } from "./locale.js";
import { ContentTile, grabProps } from "./content-tile.jsx";
import { deleteMadeCard, exportMadeCard, madeShelfCards, refreshMadeShelf, subscribeMadeShelf } from "./made-shelf.js";
import { madeCardMatches, madePayload, madeTileKey } from "./made-tile-payload.js";

const skeleton = (n) => <span className="content-tile is-loading" key={`made-loading-${n}`} aria-hidden="true"><span className="content-tile-thumb"><span className="content-tile-skeleton" /></span></span>;

/** `emptyNote`: the folder's own empty line, shown when the folder has nothing else and no card is kept. */
export default function MadeShelfTiles({ query, selectedKey, onSelect, onAssetGrab, onAssetPlace, emptyNote = null }) {
	const cards = useSyncExternalStore(subscribeMadeShelf, madeShelfCards, madeShelfCards);
	const [note, setNote] = useState("");
	const [confirmDelete, setConfirmDelete] = useState(null);
	useEffect(() => { void refreshMadeShelf(); }, []);
	if (cards === null) return [0, 1, 2].map(skeleton);
	if (!cards.length) return emptyNote ? <p className="content-empty" data-testid="made-shelf-empty">{emptyNote}</p> : null;
	const selected = cards.find((card) => madeTileKey(card.id) === selectedKey) ?? null;
	const tiles = cards.filter((card) => madeCardMatches(card, query)).map((card) => {
		const key = madeTileKey(card.id);
		const payload = madePayload(card);
		return (
			<ContentTile key={key} assetKey={key} label={card.name} type={ko("Agent made", "에이전트 제작", "智能体制作")}
				title={ko(`Drag ${card.name} into the scene, or double-click to place a copy at the origin`, `${card.name}을(를) 씬에 드래그하거나 더블클릭해 원점에 복사본을 놓으세요`, `将 ${card.name} 拖入场景，或双击在原点放置一个副本`)}
				preview={card.thumb ? <img className="content-tile-img" src={card.thumb} alt="" draggable={false} /> : <span className="content-tile-skeleton" aria-hidden="true" />}
				selected={selectedKey === key} onSelect={onSelect} grab={grabProps(onAssetGrab, payload)} onPlace={() => onAssetPlace?.(payload)} />
		);
	});
	return <>
		{tiles}
		{(selected || note) && <div className="sculpt-shelf-actions" data-testid="made-shelf-actions">
			{selected && <>
				<button type="button" data-testid="made-shelf-export" onClick={async () => setNote(await exportMadeCard(selected))}>{ko("Export", "내보내기", "导出")}</button>
				{confirmDelete === selected.id ? <>
					<button type="button" className="sculpt-shelf-delete" data-testid="made-shelf-delete-confirm"
						onClick={async () => { setConfirmDelete(null); onSelect(null); await deleteMadeCard(selected.id); setNote(ko(`Deleted ${selected.name} from Props`, `${selected.name} 소품에서 삭제함`, `已从道具删除 ${selected.name}`)); }}>
						{ko(`Delete ${selected.name}?`, `${selected.name} 삭제할까요?`, `删除 ${selected.name}？`)}
					</button>
					<button type="button" onClick={() => setConfirmDelete(null)}>{ko("Cancel", "취소")}</button>
				</> : <button type="button" data-testid="made-shelf-delete" onClick={() => setConfirmDelete(selected.id)}>{ko("Delete", "삭제")}</button>}
			</>}
			{note && <span className="sculpt-shelf-note" role="status" data-testid="made-shelf-note">{note}</span>}
		</div>}
	</>;
}
