import { useEffect, useState } from "react";
import {
	canChooseExportWorkspace,
	chooseExportWorkspace,
	clearExportWorkspace,
	loadExportWorkspace,
	requestExportWorkspacePermission,
} from "../export-workspace.js";
import { ko } from "../locale.js";
import { PreferenceRow } from "./preference-controls.jsx";

// The folder itself lives in export-workspace.js; this row only shows and changes the choice.
export default function ExportFolderPreference() {
	const [folder, setFolder] = useState(null);
	const [busy, setBusy] = useState(false);
	const [error, setError] = useState("");
	const canChoose = canChooseExportWorkspace();

	useEffect(() => {
		let live = true;
		loadExportWorkspace().then((stored) => {
			if (live) setFolder(stored ?? null);
		}, () => {});
		return () => { live = false; };
	}, []);

	// Every action marks the row busy and drops the last error before it starts,
	// and always lets go of busy, whatever the outcome.
	async function run(action) {
		setBusy(true);
		setError("");
		try {
			await action();
		} finally {
			setBusy(false);
		}
	}

	const choose = () => run(async () => {
		try {
			const handle = await chooseExportWorkspace();
			setFolder({ handle, permission: "granted" });
		} catch (err) {
			// Cancelling the picker is a choice, not a failure.
			if (err?.name !== "AbortError") setError(ko("Could not choose the export folder.", "내보내기 폴더를 고르지 못했어요."));
		}
	});

	const allow = () => {
		if (!folder) return undefined;
		const { handle } = folder;
		return run(async () => {
			const permission = await requestExportWorkspacePermission(handle);
			setFolder({ handle, permission });
		});
	};

	const backToDownloads = () => run(async () => {
		if (await clearExportWorkspace()) setFolder(null);
		else setError(ko("Could not clear the export folder.", "내보내기 폴더를 지우지 못했어요."));
	});

	const permission = folder?.permission;
	let status = null;
	if (folder && permission === "prompt") status = ko("Folder access needs to be re-allowed.", "폴더 접근을 다시 허용해야 해요.");
	else if (folder && permission === "denied") status = ko("Folder access was denied. Choose another folder or use Downloads.", "폴더 접근이 거부됐어요. 다른 폴더를 고르거나 다운로드 폴더를 쓰세요.");

	return (
		<PreferenceRow
			title={ko("Export folder", "내보내기 폴더")}
			description={canChoose
				? ko("When set, exports are written here instead of your browser's Downloads folder.", "설정하면 브라우저의 다운로드 폴더 대신 여기에 내보내요.")
				: ko("This browser cannot choose an export folder; exports continue to Downloads.", "이 브라우저는 내보내기 폴더를 고를 수 없어요. 내보내기는 계속 다운로드 폴더로 가요.")}
			testid="preferences-export-folder"
			full
		>
			<div className="v2-preferences__export-folder">
				<span className="v2-preferences__export-folder-name" data-testid="preferences-export-folder-name">
					{folder ? folder.handle?.name : ko("Browser downloads", "브라우저 다운로드")}
				</span>
				{status && <span className="v2-preferences__export-folder-status" role="status">{status}</span>}
				{error && <span className="v2-preferences__export-folder-status" role="alert">{error}</span>}
				<div className="v2-preferences__language-controls" role="group" aria-label={ko("Export folder actions", "내보내기 폴더 동작")}>
					{folder && permission !== "granted" && (
						<button type="button" className="v2-preferences__language" data-testid="settings-export-folder-allow" disabled={busy} onClick={allow}>
							{ko("Allow", "허용")}
						</button>
					)}
					<button type="button" className="v2-preferences__language" data-testid="settings-export-folder-choose" disabled={busy || !canChoose} onClick={choose}>
						{busy ? ko("Choosing…", "고르는 중…") : ko("Choose folder…", "폴더 고르기…")}
					</button>
					{folder && (
						<button type="button" className="v2-preferences__language" data-testid="settings-export-folder-clear" disabled={busy} onClick={backToDownloads}>
							{ko("Use Downloads", "다운로드 폴더 쓰기")}
						</button>
					)}
				</div>
			</div>
			<span className="v2-preferences__export-folder-note">{ko("Existing files are never overwritten; numbered names are used.", "기존 파일은 덮어쓰지 않고 번호를 붙인 이름을 써요.")}</span>
		</PreferenceRow>
	);
}
