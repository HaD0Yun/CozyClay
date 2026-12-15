// Both editors use the same gestures, shot selection and rail editing controls.
// The document owner supplies the operations that commit an edit.
import { createCameraBlock } from '../camera-block.js';
import { craneHeightAt, buildRail, simplifyStroke } from '../camera-follow.js';
import { defaultRailRange } from '../camera-rail-schedule.js';
import { railTurnAt } from '../camera-rail-head.js';
import { trackFeature } from '../analytics.js';
import { ko } from '../locale.js';
import { settleUiRefusal } from './ui-refusal.js';

export function shotControls({ appContext, notify, domain, selectedShotId, activeShot, activeCamera, cameraRail, activeShotDuration,
    tlFrameCount, tlFps, setTlFrame, setMovePlaying, setCraneSelectedIndex, craneSelectedIndex, railDraw, setRailDraw, keepHandFraming }) {
  function changeActiveCamera(patch, shotId = selectedShotId()) {
    if (!shotId) return;
    return domain.edit('shot.setCamera', { shotId, patch });
  }
  function syncActiveCameraFraming() {
    if (!appContext.shared.shotCamRef.current || appContext.shared.ikMode || appContext.shared.playMode) return;
    const shotId = selectedShotId(); // UI doors (orbit end, rail draw, follow): a refusal is logged here (#1185).
    return keepHandFraming(() => settleUiRefusal('the camera framing was not captured', () => domain.edit('shot.captureCamera', shotId ? { shotId } : {})));
  }
  function commitManualCameraFraming() { trackFeature('orbit'); return syncActiveCameraFraming(); }
  function beginCameraFramingGesture() { if (!appContext.shared.ikMode && !appContext.shared.playMode) domain.beginGesture(); }
  function setShotCameraRail(shotId, points) { return domain.run('shot.setCameraRail', { shotId, points }); }
  function clearShotCameraRail(shotId) { return domain.run('shot.clearCameraRail', { shotId }); }
  function changeCameraRail(points) { const shotId = selectedShotId(); if (shotId) return setShotCameraRail(shotId, points.map(({ x, z }) => ({ x, z }))); }
  function addCameraKeyframe(frame, shotId = selectedShotId()) {
    if (!shotId) return;
    const receipt = domain.run('shot.addKey', { shotId, frame: Math.max(0, Math.round(frame)) });
    if (receipt.authored) appContext.shared.markCraftAction?.('camera_key');
    appContext.shared.setSelectedHierarchyId('camera'); return receipt;
  }
  function moveCameraKeyframe(shotId, keyId, from, to) { if (from !== to) return settleUiRefusal('the camera key was not moved', () => domain.edit('shot.moveKey', { shotId, keyId, frame: Math.max(0, Math.round(to)) })); }
  function removeCameraKeyframe(shotId, keyId) { return domain.run('shot.removeKey', { shotId, keyId }); }
  function addTimelineShot() { return domain.run('shot.create'); }
  function splitTimelineShot(shotId) { return domain.run('shot.split', { shotId }); }
  function duplicateTimelineShot(shotId) { return domain.run('shot.duplicate', { shotId }); }
  function removeTimelineShot(shotId) { return domain.run('shot.remove', { shotId }); }
  function moveTimelineShot(shotId, startFrame) { return domain.run('shot.reorder', { shotId, startFrame }); }
  function setTimelineShotRange(shotId, startFrame, endFrame) { return domain.edit('shot.setRange', { shotId, range: { startFrame, endFrameExclusive: endFrame + 1 } }); }
  function resizeTimelineShot(shotId, edge, frame) {
    const shot = domain.read().find(row => row.id === shotId);
    return setTimelineShotRange(shotId, edge === 'start' ? Math.min(frame, shot.endFrame) : shot.startFrame, edge === 'end' ? Math.max(frame, shot.startFrame) : shot.endFrame);
  }
  function renameTimelineShot(shotId, name) { return domain.run('shot.rename', { shotId, name }); }
  function selectTimelineShot(shotId) {
    const selected = domain.read().find(row => row.id === shotId);
    if (!selected) throw new Error(`Unknown shots ID: ${shotId}`);
    appContext.shared.manualCameraOverrideRef.current = false; setTlFrame(selected.startFrame);
    appContext.shared.setSelectedHierarchyId('camera');
    if (appContext.shared.workflowMode !== 'camera') appContext.shared.selectWorkflowMode('camera');
  }
  function previewCameraShot(shotId) {
    const selected = domain.read().find(row => row.id === shotId);
    if (!selected) throw new Error(`Unknown shots ID: ${shotId}`);
    if (appContext.shared.waypointMode) return;
    if (appContext.shared.tlPlaying && appContext.shared.cameraPreviewEndRef.current === selected.endFrame) {
      appContext.shared.cameraPreviewEndRef.current = null; appContext.shared.setTlPlaying(false); return;
    }
    setMovePlaying(false); appContext.shared.manualCameraOverrideRef.current = false;
    appContext.shared.cameraPreviewEndRef.current = selected.endFrame; setTlFrame(selected.startFrame); appContext.shared.setTlPlaying(true);
  }
  function addActiveCranePoint(requestedT = null, shotId = selectedShotId()) {
    const shot = domain.read().find(row => row.id === shotId), camera = createCameraBlock(shot?.camera), points = camera.craneHeight?.points;
    if (!points || points.length >= 8) return;
    let t = Number.isFinite(requestedT) ? Math.max(0.02, Math.min(0.98, requestedT)) : null;
    if (t != null) { const nearby = points.findIndex(point => Math.abs(point.t - t) < 0.02); if (nearby >= 0) { setCraneSelectedIndex(nearby, shotId); return; } }
    let gap = 0;
    if (t == null) {
      for (let i = 1; i < points.length - 1; i++) if (points[i + 1].t - points[i].t > points[gap + 1].t - points[gap].t) gap = i;
      t = (points[gap].t + points[gap + 1].t) / 2;
    } else { gap = points.findIndex((point, index) => index < points.length - 1 && t > point.t && t < points[index + 1].t); if (gap < 0) return; }
    changeActiveCamera({ craneHeight: { points: [...points.slice(0, gap + 1), { t, height: craneHeightAt(camera.craneHeight, t), ...railTurnAt(camera.craneHeight, t) }, ...points.slice(gap + 1)] } }, shotId);
    trackFeature('crane_graph'); setCraneSelectedIndex(gap + 1, shotId);
  }
  function deleteSelectedCranePoint() {
    const points = activeCamera.craneHeight?.points;
    if (!points || craneSelectedIndex == null || craneSelectedIndex <= 0 || craneSelectedIndex >= points.length - 1) return;
    changeActiveCamera({ craneHeight: { points: points.filter((_, index) => index !== craneSelectedIndex) } }); setCraneSelectedIndex(null);
  }
  function changeCranePoints(points, options) {
    if (options?.dragging) domain.beginGesture();
    return changeActiveCamera({ craneHeight: { points } });
  }
  function changeCraneRail(points, options) {
    if (options?.dragging) domain.beginGesture();
    return changeActiveCamera({ cameraRail: points });
  }
  function toggleCameraRailDraw() {
    if (!activeShot || appContext.shared.waypointMode) return;
    domain.finishGesture();
    syncActiveCameraFraming();
    const next = !railDraw;
    if (next && activeCamera.mode !== 'rail' && settleUiRefusal('the rail mode was not set', () => changeActiveCamera({ mode: 'rail', railFollow: activeCamera.railFollow?.mode === 'off' ? defaultRailRange(activeShotDuration) : activeCamera.railFollow }, activeShot.id)) === null) return;
    trackFeature('dolly_rail'); setRailDraw(next);
    if (next) { appContext.shared.setWorkspaceLayout(current => ({ ...current, insetCollapsed: false })); notify(ko("Draw the selected Shot's rail in the Top-View", '탑뷰에서 선택한 샷의 레일을 그리세요')); }
  }
  function deleteCameraRail() {
    if (!cameraRail || !activeShot) return;
    if (settleUiRefusal('the camera rail was not deleted', () => clearShotCameraRail(activeShot.id)) === null) return; setRailDraw(false);
    notify(activeCamera.keyedRail ? ko('Original camera keys restored', '원래 카메라 키를 복원했습니다', '已恢复原摄像机关键帧') : ko('Camera rail deleted — Follow keeps the current distance', '카메라 레일 삭제됨 — 팔로우가 현재 거리를 유지합니다'));
  }
  function drawCameraRail(stroke) {
    const simplified = simplifyStroke(stroke, 0.12);
    if (simplified.length < 2) return;
    // A refused stroke (an agent turn holds the scene; the bus tells the user) draws nothing and keeps the draw mode on.
    if (settleUiRefusal('the camera rail was not drawn', () => changeCameraRail(simplified)) === null) return;
    setRailDraw(false);
    const curve = buildRail(simplified);
    if (appContext.shared.playgroundMode && activeShot && curve) {
      const travel = Math.ceil(curve.length / 4 * tlFps) + Math.round(tlFps * 0.5); // the landing rail is ridden at an easy 4 m/s
      const endFrame = Math.min(tlFrameCount - 1, activeShot.startFrame + Math.max(travel, activeShot.endFrame - activeShot.startFrame));
      setTimelineShotRange(activeShot.id, activeShot.startFrame, endFrame);
      // In the landing playground a drawn rail opens the player
      // on the shot camera, but leave playback to the visitor.
      appContext.shared.enterPreview(); appContext.shared.setTlPlaying(false); setTlFrame(activeShot.startFrame);
      notify(ko('Rail drawn — you are looking through the shot camera. Press ▶ to ride it; Esc goes back to flying.', '레일 완성 — 샷 카메라 시점으로 전환했습니다. ▶ 로 재생, Esc 로 복귀', '轨道已绘制 — 现在通过镜头摄像机观看。按 ▶ 沿轨道播放；按 Esc 返回自由飞行。')); return;
    }
    const length = curve ? curve.length.toFixed(1) : '?'; notify(ko(`Camera rail drawn — ${length} m, ${simplified.length} control points`, `카메라 레일 완성 — ${length} m, 제어점 ${simplified.length}개`, `摄像机轨道已绘制 — ${length} m，${simplified.length} 个控制点`));
  }
  return { changeActiveCamera,
    syncActiveCameraFraming, commitManualCameraFraming, beginCameraFramingGesture,
    setShotCameraRail, clearShotCameraRail, addCameraKeyframe, moveCameraKeyframe, removeCameraKeyframe,
    addTimelineShot, splitTimelineShot, duplicateTimelineShot, removeTimelineShot, moveTimelineShot, setTimelineShotRange,
    resizeTimelineShot, renameTimelineShot, selectTimelineShot, previewCameraShot, addActiveCranePoint, deleteSelectedCranePoint,
    changeCranePoints, changeCraneRail, toggleCameraRailDraw, deleteCameraRail, drawCameraRail };
}
