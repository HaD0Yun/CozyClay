import { Component } from "react";
import { ko } from "./locale.js";
import { reportRenderCrash } from "./crash-telemetry.js";

const DYNAMIC_IMPORT_ERROR = "Failed to fetch dynamically imported module:";
const DYNAMIC_IMPORT_RETRY_KEY = "cozyclay.dynamic-import-retry.v1";
const isDynamicImportFailure = (error) => typeof error?.message === "string" && error.message.startsWith(DYNAMIC_IMPORT_ERROR);

/**
 * The outermost safety net for the whole Studio tree. Without it, a throw
 * during render unmounts everything and leaves a blank page sitting over a
 * document that keeps autosaving. Instead it says what broke and offers a
 * reload, which picks up again from the last autosave. It leans on nothing
 * but `ko()` on purpose, so the fallback still renders when app state is bad.
 */
export default class ErrorBoundary extends Component {
	constructor(props) {
		super(props);
		this.state = { error: null };
	}

	static getDerivedStateFromError(error) {
		return { error };
	}

	componentDidCatch(error, info) {
		if (isDynamicImportFailure(error)) {
			try {
				if (!sessionStorage.getItem(DYNAMIC_IMPORT_RETRY_KEY)) {
					sessionStorage.setItem(DYNAMIC_IMPORT_RETRY_KEY, "1");
					window.location.reload();
					return;
				}
			} catch {
				// Keep the crash screen when session storage is unavailable.
			}
		}
		console.error("[cozyclay] render crash", error, info?.componentStack ?? "");
		reportRenderCrash(error);
	}

	render() {
		if (!this.state.error) return this.props.children;
		return (
			<div className="crash-screen" role="alert">
				<h1>{ko("The studio hit a render error", "스튜디오에서 렌더링 오류가 발생했습니다")}</h1>
				<p>{ko("Scenes autosave as you work, so reloading resumes from the last saved state.", "장면은 작업하는 동안 자동 저장되므로, 새로고침하면 마지막으로 저장된 상태에서 이어집니다.")}</p>
				<pre className="crash-detail">{String(this.state.error.message || this.state.error)}</pre>
				<button type="button" onClick={() => window.location.reload()}>
					{ko("Reload the studio", "스튜디오 새로고침")}
				</button>
			</div>
		);
	}
}
