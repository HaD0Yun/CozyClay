import { createTimelineNote, NOTE_MAX } from "../timeline-notes.js";
import { createStableItemId } from "../stable-items.js";
import { playbackFrame } from "../motion/playback-frame-store.js";
import { ko } from "../locale.js";

function edit(shell, characterId, modify) {
	shell.castDomain.update(characterId, entry => ({
		layer: { ...entry.layer, notes: modify(entry.layer?.notes ?? []) },
	}));
}

export function dropNoteAtPlayhead(shell) {
	const active = shell.activeChar;
	if (!active?.id) return;
	if (active.layer?.notes?.length >= NOTE_MAX) {
		shell.setToast(ko("The note lane is full", "노트가 가득 찼어요", "标记轨道已满"));
		return;
	}
	const note = createTimelineNote({ id: createStableItemId("note"), frame: playbackFrame(), frameCount: shell.tlFrameCount });
	edit(shell, active.id, rows => [...rows, note]);
}

export function reopenNote(shell, _id, note) { shell.setTlFrame(note.frame); }
export function noteLabel(note) { return ko("Note", "노트", "标记") + " · " + note.frameStart + "–" + note.frameEnd; }
export function removeNote(shell, id, noteId) { edit(shell, id, rows => rows.filter(row => row.id !== noteId)); }
export function setNoteRange(shell, id, noteId, range) {
	edit(shell, id, rows => rows.map(row => row.id === noteId ? { ...row, ...range } : row));
}
