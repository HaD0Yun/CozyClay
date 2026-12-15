export function editorAspect(camera, pane) {
	const area = pane?.getBoundingClientRect();
	const left = pane?.ownerDocument.querySelector(".studio-left-column")?.getBoundingClientRect();
	const right = pane?.ownerDocument.querySelector(".studio-right-column")?.getBoundingClientRect();
	const width = area && (right?.width ? right.left : area.right) - (left?.width ? left.right : area.left);
	return width > 50 && area.height > 0 ? width / area.height : camera.aspect;
}
