import { SCENE_NODE } from "../scene-node/mode.js";
import { useContext, useEffect, useRef } from "react";
import { AppContext } from "../app-context.js";
import Foldout from "./Foldout.jsx";
import { ko } from "../locale.js";
import { Field, Vector3Row } from "../ui.jsx";
import { sceneObjectNameDisplayKo } from "../app-stage.jsx";
import { MESH_KIND, CUTOUT_KIND, EMPTY_KIND, SCULPT_KIND, CUTOUT_DEFAULT_HEIGHT, OBJECT_COLORS, normalizeObjectColor } from "../scene-objects.js";
import { MESH_HEIGHT_MIN } from "../scene-mesh.js";
import { autoColorHex } from "../auto-color.js";
import { isImeComposing } from "../ime.js";

export default function ObjectTransformPanel({
	selectedSceneObject, snapEnabled, setSnapEnabled, attachTargetLabel,
	sceneObjects, beginSceneTransaction, endSceneTransaction, matteCanvasRef, matteStats, matteMode,
	setMatteMode, matteEditorRef, matteTolerance, setMatteTolerance, matteBrush, setMatteBrush, matteShrink,
	setMatteShrink, matteFeather, setMatteFeather, matteBusy, autoColor,
	recentObjectColors, rememberSceneObjectColor, objectColorDraft, setObjectColorDraft,
}) {
	const app = useContext(AppContext), session = useRef(null);
	const run = (...args) => {
		const result = app.bus.run(...args);
		const show = receipt => { if (!receipt.ok) app.notify(receipt.message); return receipt; };
		return result?.then ? result.then(show) : show(result);
	};
	function finish(commit = true) {
		const active = session.current;
		if (!active) return;
		session.current = null;
		return endSceneTransaction(active.txId, { commit });
	}
	function begin(field) {
		if (session.current?.field !== field) finish();
		if (!session.current) {
			const txId = beginSceneTransaction({ owner: `inspector:${field}`, cancel: () => { session.current = null; } });
			session.current = { field, txId };
		}
		return session.current.txId;
	}
	const updateArgs = (patch, txId) => txId
		? ['run.update', { txId, args: { id: selectedSceneObject.id, patch } }]
		: ['object.update', { id: selectedSceneObject.id, patch }];
	const endKey = event => {
		if ((event.key === 'Enter' && !isImeComposing(event)) || event.key === 'Escape') {
			event.stopPropagation(); finish(event.key === 'Enter'); setObjectColorDraft(null);
		}
	};
	useEffect(() => () => finish(false), [selectedSceneObject?.id]);
	return (
<Foldout hidden={!selectedSceneObject} title={ko("Transform", "변환")}>
						{selectedSceneObject && (
							<>
								{!SCENE_NODE && <p className="inspector-hint v2-details-hint">{ko("Type a value and press Enter, or drag a number sideways to scrub (Shift for fine).", "값을 입력하고 Enter를 누르거나 숫자를 좌우로 끌어 조절하세요(Shift는 미세 조정).")}</p>}
								<label className="check snap-toggle details-toggle-row" title={SCENE_NODE ? ko("Hold Ctrl to invert", "Ctrl을 누르면 반대로 적용", "按住 Ctrl 反转") : undefined}>
									<span>
									{SCENE_NODE ? ko("Snap to grid", "격자 맞춤", "吸附到网格") : ko(<>Snap to grid — hold <kbd>Ctrl</kbd> to invert</>, <>격자에 맞추기 — <kbd>Ctrl</kbd>을 누르고 있으면 반대로</>, <>吸附到网格 — 按住 <kbd>Ctrl</kbd> 反转</>)}
									</span>
									<input type="checkbox" checked={snapEnabled} onChange={(event) => setSnapEnabled(event.target.checked)} />
								</label>
						<Field label={ko("Name", "이름")}>
									<input
										type="text"
										value={sceneObjectNameDisplayKo(selectedSceneObject.name)}
										onChange={(event) => run(...updateArgs({ name: event.target.value }, begin('name')))}
										onBlur={() => finish()}
										onKeyDown={endKey}
									/>
								</Field>
								{/* A carried prop has no grouping parent to pick — the character
								    IS its parent — so the dropdown gives way to what it is
								    riding and the way off it. Detaching here is the Props drop,
								    numbers and all. */}
								{selectedSceneObject.attach ? (
									<Field label={ko("Attached to", "부착 대상")}>
										<div className="attach-target">
											<span>{attachTargetLabel(selectedSceneObject.attach)}</span>
											<button
												type="button"
												className="btn ghost"
												onClick={() => run('object.detach', { objectId: selectedSceneObject.id })}
												title={ko("Put it back in the set, where it is now", "지금 있는 자리에 그대로 세트로 되돌립니다")}
											>
												{ko("Detach", "분리")}
											</button>
										</div>
									</Field>
								) : (
								<Field label={ko("Parent", "상위 그룹")}>
									<select
										value={selectedSceneObject.parent ?? ""}
										onChange={(event) => {
											const parent = event.target.value || null;
											run(parent ? 'object.group' : 'object.ungroup', { ...(parent ? { parent } : {}), children: [selectedSceneObject.id] });
										}}
									>
										<option value="">{ko("(none)", "(없음)")}</option>
										{sceneObjects
											.filter((object) => object.id !== selectedSceneObject.id)
											.map((object) => (
												<option key={object.id} value={object.id}>{sceneObjectNameDisplayKo(object.name)}</option>
											))}
									</select>
								</Field>
								)}
								<Vector3Row
							label={ko("Position", "위치")}
									fields={[
										{ axis: "X", value: selectedSceneObject.x, step: 0.05, precision: 2, scrubRange: 5, onChange: (x, token) => run(...updateArgs({ x }, token)), onScrubStart: beginSceneTransaction, onScrubEnd: endSceneTransaction },
										{ axis: "Y", value: selectedSceneObject.y ?? 0, step: 0.05, precision: 2, scrubRange: 5, onChange: (y, token) => run(...updateArgs({ y }, token)), onScrubStart: beginSceneTransaction, onScrubEnd: endSceneTransaction },
										{ axis: "Z", value: selectedSceneObject.z, step: 0.05, precision: 2, scrubRange: 5, onChange: (z, token) => run(...updateArgs({ z }, token)), onScrubStart: beginSceneTransaction, onScrubEnd: endSceneTransaction },
									]}
								/>
								<Vector3Row
							label={ko("Rotation", "회전")}
									fields={[
										{ axis: "X", value: selectedSceneObject.rotX ?? 0, step: 1, precision: 1, scrubRange: 180, onChange: (rotX, token) => run(...updateArgs({ rotX }, token)), onScrubStart: beginSceneTransaction, onScrubEnd: endSceneTransaction },
										{ axis: "Y", value: selectedSceneObject.rot, step: 1, precision: 1, scrubRange: 180, onChange: (rot, token) => run(...updateArgs({ rot }, token)), onScrubStart: beginSceneTransaction, onScrubEnd: endSceneTransaction },
										{ axis: "Z", value: selectedSceneObject.rotZ ?? 0, step: 1, precision: 1, scrubRange: 180, onChange: (rotZ, token) => run(...updateArgs({ rotZ }, token)), onScrubStart: beginSceneTransaction, onScrubEnd: endSceneTransaction },
									]}
								/>
								<Vector3Row
							label={ko("Scale", "크기")}
									fields={[
										{ axis: "X", value: selectedSceneObject.scaleX ?? 1, step: 0.05, precision: 2, scrubRange: 4, onChange: (scaleX, token) => run(...updateArgs({ scaleX }, token)), onScrubStart: beginSceneTransaction, onScrubEnd: endSceneTransaction },
										{ axis: "Y", value: selectedSceneObject.scaleY ?? 1, step: 0.05, precision: 2, scrubRange: 4, onChange: (scaleY, token) => run(...updateArgs({ scaleY }, token)), onScrubStart: beginSceneTransaction, onScrubEnd: endSceneTransaction },
										{ axis: "Z", value: selectedSceneObject.scaleZ ?? 1, step: 0.05, precision: 2, scrubRange: 4, onChange: (scaleZ, token) => run(...updateArgs({ scaleZ }, token)), onScrubStart: beginSceneTransaction, onScrubEnd: endSceneTransaction },
									]}
								/>
								{selectedSceneObject.renderer === MESH_KIND && (
									<>
										<Field label={ko("Height (m)", "높이 (m)")}>
											<input
												type="number"
												data-field="mesh-height"
												min={MESH_HEIGHT_MIN}
												step="0.05"
												value={selectedSceneObject.height ?? 1}
												onChange={(event) => run(...updateArgs({ height: Number(event.target.value) }, begin('height')))}
												onBlur={() => finish()} onKeyDown={endKey}
											/>
										</Field>
										<label className="check details-toggle-row">
											<span>{ko("Clay", "클레이")}</span>
											<input
												type="checkbox"
												data-field="mesh-clay"
												checked={selectedSceneObject.clay === true}
												onChange={(event) => run(...updateArgs({ clay: event.target.checked }))}
											/>
										</label>
									</>
								)}
								{selectedSceneObject.renderer === CUTOUT_KIND && (
									<>
										<Field label={ko("Card height (m)", "판 높이 (m)")}>
											<input
												type="number"
												data-field="cutout-height"
												min="0.05"
												step="0.05"
												value={selectedSceneObject.height ?? CUTOUT_DEFAULT_HEIGHT}
												onChange={(event) => run(...updateArgs({ height: Number(event.target.value) }, begin('height')))}
												onBlur={() => finish()} onKeyDown={endKey}
											/>
										</Field>
										<Field label={ko("Card width (m)", "판 너비 (m)")}>
											<input
												type="number"
												data-field="cutout-width"
												min="0.05"
												step="0.05"
												value={Number((selectedSceneObject.footprint?.width ?? 0).toFixed(2))}
												onChange={(event) => run(...updateArgs({ width: Number(event.target.value) }, begin('width')))}
												onBlur={() => finish()} onKeyDown={endKey}
											/>
										</Field>
										<p className="inspector-hint">
											{ko(`The width follows the picture's ${(selectedSceneObject.aspect ?? 1).toFixed(2)} aspect when you change the height. Setting the width on its own, or dragging the gizmo's X axis, stretches the picture. Measure against something known: a door is 2 m, a person 1.8 m.`,
												`높이를 바꾸면 너비는 사진 비율 ${(selectedSceneObject.aspect ?? 1).toFixed(2)}을 따라갑니다. 너비만 따로 바꾸거나 기즈모의 X축을 끌면 사진이 늘어납니다. 아는 크기와 견주어 보세요: 문은 2 m, 사람은 1.8 m입니다.`,
												`更改高度时，宽度会跟随图片的 ${(selectedSceneObject.aspect ?? 1).toFixed(2)} 宽高比。单独设置宽度，或拖动控制器的 X 轴，会拉伸图片。可参照已知尺寸：门高 2 米，人高 1.8 米。`)}
										</p>
										{Math.abs((selectedSceneObject.stretch ?? 1) - 1) > 0.005 && (
											<p className="inspector-hint">
												<button
													type="button"
													className="ghost"
													data-field="cutout-unstretch"
													onClick={() => run(...updateArgs({ stretch: 1 }))}
												>
														{ko(`Back to the picture's proportions (now ${((selectedSceneObject.stretch ?? 1) * 100).toFixed(0)}%)`,
															`사진 비율로 되돌리기 (지금 ${((selectedSceneObject.stretch ?? 1) * 100).toFixed(0)}%)`,
															`恢复图片原始比例（当前 ${((selectedSceneObject.stretch ?? 1) * 100).toFixed(0)}%）`)}
												</button>
												</p>
										)}
										<div className="matte-editor">
											{selectedSceneObject.matteAssetId && (
												<p className="inspector-hint matte-state">
													{ko("This card's background is removed. You are editing the original photograph — apply again to change what goes.", "이 판의 배경은 지워져 있습니다. 지금은 원본 사진을 편집하는 중이며, 다시 적용하면 지울 부분이 바뀝니다.")}
												</p>
											)}
											{/* Focusable so space-drag can pan the picture. Undo stays on the
											    buttons: Ctrl+Z belongs to the scene. */}
											<canvas
												ref={matteCanvasRef}
												className="matte-canvas"
												tabIndex={0}
												aria-label={ko("Background editor — drag over the background to cut it out", "배경 편집기 — 배경 위를 끌어서 잘라 내세요")}
											/>
											<p className="inspector-hint">
												{matteStats.painted
													? ko(`${Math.round(matteStats.coverage * 100)}% of the picture marked — purple is what goes.`,
														`사진의 ${Math.round(matteStats.coverage * 100)}%가 표시됨 — 보라색 부분이 지워집니다.`,
														`已标记图片的 ${Math.round(matteStats.coverage * 100)}% — 紫色部分将被移除。`)
													: ko("Drag over the background — the cut grows out from wherever the brush touches.", "배경 위를 끌어 보세요 — 붓이 닿은 곳에서부터 잘라 낼 영역이 퍼져 나갑니다.")}
											</p>
										</div>
										{/* Left: what the brush does. Right: what to do about it — Clear
										    sits with Undo and Redo because it is the same kind of act. */}
										<div className="matte-tools">
											<div className="presets matte-modes">
												{[["paint", ko("Cut out", "잘라 내기")], ["erase", ko("Bring back", "되살리기")]].map(([mode, label]) => (
													<button
														type="button"
														key={mode}
														className={matteMode === mode ? "active" : ""}
														onClick={() => {
															setMatteMode(mode);
															matteEditorRef.current?.setMode(mode);
														}}
													>
														{label}
													</button>
												))}
											</div>
											<div className="matte-history">
												<div className="presets matte-modes matte-icons">
													<button
														type="button"
														title={ko("Undo", "실행 취소")}
														aria-label={ko("Undo", "실행 취소")}
														disabled={!matteStats.canUndo}
														onClick={() => matteEditorRef.current?.undo()}
													>
														<span aria-hidden="true">↶</span>
													</button>
													<button
														type="button"
														title={ko("Redo", "다시 실행")}
														aria-label={ko("Redo", "다시 실행")}
														disabled={!matteStats.canRedo}
														onClick={() => matteEditorRef.current?.redo()}
													>
														<span aria-hidden="true">↷</span>
													</button>
												</div>
												<div className="presets matte-modes matte-icons matte-clear">
													<button
														type="button"
														title={ko("Clear the selection", "선택 지우기")}
														aria-label={ko("Clear the selection", "선택 지우기")}
														onClick={() => matteEditorRef.current?.clear()}
													>
														<span aria-hidden="true">🗑</span>
													</button>
												</div>
											</div>
										</div>
										<div className="matte-slider">
											<label htmlFor="matte-tolerance">{ko("Tolerance", "허용 범위")}</label>
											<input
												id="matte-tolerance"
												type="range"
												min="0.02"
												max="0.6"
												step="0.01"
												value={matteTolerance}
												onChange={(event) => {
													const value = Number(event.target.value);
													setMatteTolerance(value);
													matteEditorRef.current?.setTolerance(value);
												}}
											/>
											<input
												type="number"
												data-field="matte-tolerance"
												min="0.02"
												max="0.6"
												step="0.01"
												value={matteTolerance}
												aria-label={ko("Tolerance", "허용 범위")}
												onChange={(event) => {
													const value = Number(event.target.value);
													if (!Number.isFinite(value)) return;
													setMatteTolerance(value);
													matteEditorRef.current?.setTolerance(value);
												}}
											/>
										</div>
										<div className="matte-slider">
											<label htmlFor="matte-brush">{ko("Brush", "붓 크기")}</label>
											<input
												id="matte-brush"
												type="range"
												min="2"
												max="200"
												step="1"
												value={matteBrush}
												onChange={(event) => {
													const value = Number(event.target.value);
													setMatteBrush(value);
													matteEditorRef.current?.setBrush(value);
												}}
											/>
											<input
												type="number"
												data-field="matte-brush"
												min="2"
												max="200"
												step="1"
												value={matteBrush}
												aria-label={ko("Brush size", "붓 크기")}
												onChange={(event) => {
													const value = Number(event.target.value);
													if (!Number.isFinite(value)) return;
													setMatteBrush(value);
													matteEditorRef.current?.setBrush(value);
												}}
											/>
										</div>
										<div className="matte-slider">
											<label htmlFor="matte-shrink">{ko("Edge shrink", "가장자리 먹기")}</label>
											<input
												id="matte-shrink"
												type="range"
												min="0"
												max="3"
												step="0.5"
												value={matteShrink}
												onChange={(event) => setMatteShrink(Number(event.target.value))}
											/>
											<input
												type="number"
												data-field="matte-shrink"
												min="0"
												max="3"
												step="0.5"
												value={matteShrink}
												aria-label={ko("Edge shrink", "가장자리 먹기")}
												onChange={(event) => {
													const value = Number(event.target.value);
													if (Number.isFinite(value)) setMatteShrink(value);
												}}
											/>
										</div>
										<div className="matte-slider">
											<label htmlFor="matte-feather">{ko("Edge feather", "가장자리 부드럽게")}</label>
											<input
												id="matte-feather"
												type="range"
												min="0"
												max="3"
												step="0.5"
												value={matteFeather}
												onChange={(event) => setMatteFeather(Number(event.target.value))}
											/>
											<input
												type="number"
												data-field="matte-feather"
												min="0"
												max="3"
												step="0.5"
												value={matteFeather}
												aria-label={ko("Edge feather", "가장자리 부드럽게")}
												onChange={(event) => {
													const value = Number(event.target.value);
													if (Number.isFinite(value)) setMatteFeather(value);
												}}
											/>
										</div>
										<p className="inspector-hint">
											{ko("Tolerance is how far a drag spreads: low keeps to one flat colour, high walks across a shaded wall. It applies to the next drag and to Auto-detect, not to what is already purple.", "허용 범위는 한 번 끌 때 퍼지는 정도입니다. 낮으면 한 가지 평평한 색에 머물고, 높으면 그늘진 벽까지 넘어갑니다. 다음 끌기와 자동 감지에 적용되며, 이미 보라색인 부분은 바뀌지 않습니다.")}
										</p>
										<button
											type="button"
											className="btn ghost full"
											onClick={() => {
												const added = matteEditorRef.current?.autoDetect(matteTolerance) ?? 0;
												if (!added) {
													app.notify(ko("Auto-detect found nothing new to paint — raise the tolerance, or paint it by hand",
														"자동 감지로 새로 칠할 곳을 찾지 못했습니다 — 허용 범위를 올리거나 직접 칠하세요",
														"自动识别没有找到可新标记的区域 — 请提高容差，或手动涂抹"));
												}
											}}
										>
											{ko("Auto-detect background", "배경 자동 감지")}
										</button>
										<button
											type="button"
											className="btn primary full matte-apply"
											disabled={matteBusy || !matteStats.painted}
											onClick={() => run('object.matte', { objectId: selectedSceneObject.id })}
										>
											{matteBusy
												? ko("Removing…", "지우는 중…")
												: matteStats.painted
												? ko(`Remove what is purple — ${Math.round(matteStats.coverage * 100)}% of the picture`,
													`보라색 부분 지우기 — 사진의 ${Math.round(matteStats.coverage * 100)}%`,
													`移除紫色部分 — 占图片的 ${Math.round(matteStats.coverage * 100)}%`)
												: ko("Nothing is marked yet", "아직 표시한 곳이 없습니다")}
										</button>
										<p className="inspector-hint">
											{ko("Cut out grows the selection from wherever you drag; Bring back is the same growth fenced to what is already selected, so one drag returns a wrongly-cut region whole. Applying removes exactly what is purple and trims the empty margin — the card keeps the original photograph and this selection, so you can come back and change your mind.", "잘라 내기는 끄는 곳에서부터 선택을 넓히고, 되살리기는 같은 방식으로 넓히되 이미 선택된 곳 안에서만 움직이므로 한 번 끌면 잘못 잘린 영역이 통째로 돌아옵니다. 적용하면 보라색 부분만 정확히 지우고 빈 여백을 잘라 냅니다. 판은 원본 사진과 이 선택을 간직하므로 나중에 돌아와 마음을 바꿀 수 있습니다.")}
										</p>
									</>
								)}
								{selectedSceneObject.renderer !== CUTOUT_KIND && selectedSceneObject.renderer !== EMPTY_KIND && selectedSceneObject.renderer !== SCULPT_KIND && (selectedSceneObject.renderer !== MESH_KIND || selectedSceneObject.clay) && (
									// One swatch shows the colour; the row opens only when you want
									// to change it, instead of six chips sitting there all day.
									<details className="object-colors-pop">
										<summary
										className="object-color current"
										style={{ background: selectedSceneObject.color }}
										aria-label={ko("Object colour", "오브젝트 색상")}
										title={ko("Object colour", "오브젝트 색상")}
									/>
									{/* The displayed color while auto-color mode is on — the "hex"
									    made visible. Computed inline off the RAW object; the swatch
									    above keeps showing the authored color it returns to. */}
									{autoColor && (
										<span className="auto-color-hex">{ko("auto ", "자동 ")}{autoColorHex(selectedSceneObject.id)}</span>
									)}
									<div className="object-colors" role="group" aria-label={ko("Object colour", "오브젝트 색상")}>
										{OBJECT_COLORS.map((color) => (
											<button
												type="button"
												key={color}
												className={"object-color" + (selectedSceneObject.color === color ? " active" : "")}
												style={{ background: color }}
												aria-label={ko(`Colour ${color}`, `색상 ${color}`, `颜色 ${color}`)}
												aria-pressed={selectedSceneObject.color === color}
												onClick={(event) => {
													run(...updateArgs({ color }));
													event.currentTarget.closest("details")?.removeAttribute("open");
												}}
											/>
										))}
										{/* Recently mixed tints, fenced off from the presets by a
										    rule: they are this browser's memory, not the palette,
										    and MCP's update_object can put any hex on a prop — an
										    author has to be able to reach the same colour back. */}
										{recentObjectColors.length > 0 && <span className="object-colors-split" aria-hidden="true" />}
										{recentObjectColors.map((color) => (
											<button
												type="button"
												key={color}
												className={"object-color" + (selectedSceneObject.color === color ? " active" : "")}
												style={{ background: color }}
												aria-label={ko(`Recent colour ${color}`, `최근 색상 ${color}`, `最近使用的颜色 ${color}`)}
												aria-pressed={selectedSceneObject.color === color}
												onClick={(event) => {
													run(...updateArgs({ color }));
													rememberSceneObjectColor(color);
													event.currentTarget.closest("details")?.removeAttribute("open");
												}}
											/>
										))}
										{/* The free colour: the native picker for choosing one, the
										    hex field for typing or reading back an exact value. Neither
										    closes the popover the way a preset does — a picker drag and
										    a half-typed hex both fire change after change, and a row
										    that vanished mid-edit would be unusable. */}
										<input
											type="color"
											className="object-color object-color-free"
											value={normalizeObjectColor(selectedSceneObject.color) ?? "#ffffff"}
											title={ko("Custom colour", "직접 고른 색상")}
											aria-label={ko("Custom colour", "직접 고른 색상")}
											onChange={(event) => {
												const color = normalizeObjectColor(event.target.value);
												if (!color) return;
												run(...updateArgs({ color }, begin('color')));
												rememberSceneObjectColor(color);
											}}
											onBlur={() => finish()} onKeyDown={endKey}
										/>
										<input
											type="text"
											className="object-color-hex"
											// Idle, the field IS the object's colour — including one an
											// agent set through MCP's update_object, which the palette
											// alone could never show. Mid-edit the draft takes over.
											value={objectColorDraft ?? selectedSceneObject.color}
											spellCheck={false}
											maxLength={7}
											placeholder="#rrggbb"
											title={ko("Colour hex", "색상 hex")}
											aria-label={ko("Colour hex", "색상 hex")}
											onChange={(event) => {
												setObjectColorDraft(event.target.value);
												const color = normalizeObjectColor(event.target.value);
												if (!color) return; // a typo is a keystroke, not a repaint
												run(...updateArgs({ color }, begin('hex')));
												rememberSceneObjectColor(color);
											}}
											onBlur={() => { finish(); setObjectColorDraft(null); }}
											onKeyDown={endKey}
										/>
										</div>
									</details>
								)}
							</>
						)}
					</Foldout>
	);
}
