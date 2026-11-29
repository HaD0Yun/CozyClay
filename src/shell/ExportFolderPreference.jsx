import { useEffect, useState } from "react";
import { ko } from "../locale.js";
import {
	canChooseExportWorkspace,
	chooseExportWorkspace,
	clearExportWorkspace,
	loadExportWorkspace,
	requestExportWorkspacePermission,
} from "../export-workspace.js";
import { PreferenceRow } from "./preference-controls.jsx";

// The Export page's folder row: exports go to a chosen folder instead of the
// browser's Downloads. export-workspace.js remembers the folder handle; this
// row only shows it and asks for it.
export default function ExportFolderPreference() {
	const [workspace, setWorkspace] = useState(null);
	const [busy, setBusy] = useState(false);
	const [error, setError] = useState(null);
	const supported = canChooseExportWorkspace();

	useEffect(() => {
		let alive = true;
		loadExportWorkspace().then((loaded) => {
			if (alive) setWorkspace(loaded);
		}, () => {});
		return () => {
			alive = false;
		};
	}, []);

	async function run(action) {
		setBusy(true);
		setError(null);
		try {
			await action();
		} finally {
			setBusy(false);
		}
	}

	const choose = () => run(async () => {
		try {
			const handle = await chooseExportWorkspace();
			setWorkspace({ handle, permission: "granted" });
		} catch (failure) {
			if (failure?.name !== "AbortError") setError(ko("Could not choose the export folder.", "내보내기 폴더를 고르지 못했어요."));
		}
	});

	const allow = () => {
		const handle = workspace?.handle;
		if (!handle) return undefined;
		return run(async () => {
			const permission = await requestExportWorkspacePermission(handle);
			setWorkspace({ handle, permission });
		});
	};

	const clear = () => run(async () => {
		if (await clearExportWorkspace()) setWorkspace(null);
		else setError(ko("Could not clear the export folder.", "내보내기 폴더를 지우지 못했어요."));
	});

	const permission = workspace?.permission;
	const status = !workspace ? null
		: permission === "prompt" ? ko("Folder access needs to be re-allowed.", "폴더 접근을 다시 허용해야 해요.")
		: permission === "denied" ? ko("Folder access was denied. Choose another folder or use Downloads.", "폴더 접근이 거부됐어요. 다른 폴더를 고르거나 다운로드 폴더를 쓰세요.")
		: null;

	return (
		<PreferenceRow
			title={ko("Export folder", "내보내기 폴더")}
			description={supported
				? ko("When set, exports are written here instead of your browser's Downloads folder.", "설정하면 내보낸 파일을 브라우저 다운로드 폴더 대신 여기에 저장해요.")
				: ko("This browser cannot choose an export folder; exports continue to Downloads.", "이 브라우저는 내보내기 폴더를 고를 수 없어요. 내보낸 파일은 계속 다운로드 폴더로 갑니다.")}
			testid="preferences-export-folder"
			full
		>
			<div className="v2-preferences__export-folder">
				<span className="v2-preferences__export-folder-name" data-testid="preferences-export-folder-name">
					{workspace ? workspace.handle.name : ko("Browser downloads", "브라우저 다운로드")}
				</span>
				{status && <span className="v2-preferences__export-folder-status" role="status">{status}</span>}
				{error && <span className="v2-preferences__export-folder-status" role="alert">{error}</span>}
				<div className="v2-preferences__language-controls" role="group" aria-label={ko("Export folder actions", "내보내기 폴더 작업")}>
					{workspace && permission !== "granted" && (
						<button type="button" className="v2-preferences__language" data-testid="settings-export-folder-allow" disabled={busy} onClick={allow}>
							{ko("Allow", "허용")}
						</button>
					)}
					<button type="button" className="v2-preferences__language" data-testid="settings-export-folder-choose" disabled={busy || !supported} onClick={choose}>
						{busy ? ko("Choosing…", "고르는 중…") : ko("Choose folder…", "폴더 선택…")}
					</button>
					{workspace && (
						<button type="button" className="v2-preferences__language" data-testid="settings-export-folder-clear" disabled={busy} onClick={clear}>
							{ko("Use Downloads", "다운로드 폴더 사용")}
						</button>
					)}
				</div>
			</div>
			<span className="v2-preferences__export-folder-note">
				{ko("Existing files are never overwritten; numbered names are used.", "기존 파일은 덮어쓰지 않고 번호를 붙인 이름으로 저장해요.")}
			</span>
		</PreferenceRow>
	);
}
