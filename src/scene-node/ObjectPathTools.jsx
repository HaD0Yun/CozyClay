import { useEffect, useRef, useState } from "react";
import { ko } from "../locale.js";
import ToolLabel from "./ToolLabel.jsx";
import { SCENE_NODE } from "./mode.js";

// Selection alone never replaces the timeline. A completed path can be
// opened for detailed editing, then closed without deselecting the object.
export function useObjectPathTools(object, drawing, toggleDrawing) {
	const [editing, setEditing] = useState(null);
	const owner = object?.id;
	const previousOwner = useRef(owner);
	const open = Boolean(object?.path && editing === owner);
	if (editing != null && !open) setEditing(null);
	useEffect(() => {
		if (!SCENE_NODE) return;
		if (owner !== previousOwner.current && drawing) toggleDrawing?.();
		previousOwner.current = owner;
	}, [owner, drawing, toggleDrawing]);

	useEffect(() => {
		if (!SCENE_NODE || !(drawing || open)) return;
		const escape = (e) => {
			if (e.key !== "Escape" || e.defaultPrevented || e.isComposing) return;
			if (e.target.closest?.("input, textarea, [contenteditable], [role=dialog]")) return;
			e.preventDefault();
			if (drawing) toggleDrawing?.();
			else setEditing(null);
		};
		document.addEventListener("keydown", escape);
		return () => document.removeEventListener("keydown", escape);
	}, [drawing, open, toggleDrawing]);

	if (!SCENE_NODE || !object) return { pathObject: object, pathControl: null };
	const label = drawing ? ko("Cancel drawing", "그리기 취소", "取消绘制")
		: open ? ko("Back to tracks", "트랙으로", "返回轨道")
		: object.path ? ko("Edit path", "경로 편집", "编辑路径") : ko("Draw path", "경로 그리기");
	const pathControl = (
		<button
			type="button"
			className="scene-path-action"
			data-testid="scene-path-action"
			data-active={drawing || open || undefined}
			aria-label={label}
			aria-expanded={object.path ? open : undefined}
			title={`${object.name} · ${label}`}
			onClick={() => {
				if (drawing || !object.path) toggleDrawing?.();
				else setEditing(open ? null : owner);
			}}
		>
			<ToolLabel icon={drawing ? "cancel" : open ? "back" : object.path ? "edit" : "path"}>{label}</ToolLabel>
		</button>
	);
	return { pathObject: open ? object : null, pathControl };
}
