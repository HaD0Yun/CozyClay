// What the update notice tells this launch to do (#1413): the launcher's finer
// install kind and host (bin/update-kind.mjs) mapped to the one command to copy
// and the dialog text. Closed values only: a body that names anything else
// reads as the install the telemetry kind stands for, started from a terminal.
import { ko } from "../locale.js";

const INSTALLS = new Set(["clone", "npx", "global", "local", "other"]);
const HOSTS = new Set(["none", "installer", "desktop", "store"]);
export const GLOBAL_COMMAND = "npm install -g cozyclay@latest";
// The same table as bin/update-kind.mjs updateCommandOf; test/verify-update-client.mjs holds them equal.
const COMMANDS = { clone: "git pull", npx: "npx cozyclay@latest", global: GLOBAL_COMMAND, local: "npm update cozyclay" };

/** { install, host, command } from a route body and its already-normalized telemetry kind. command null: nothing to copy. */
export function launchOf(body, kind) {
	const install = INSTALLS.has(body?.install) ? body.install : kind === "npx" || kind === "clone" ? kind : "global";
	const host = HOSTS.has(body?.host) ? body.host : "none";
	return { install, host, command: host === "none" ? COMMANDS[install] ?? null : null };
}

/** The dialog text for an "available" notice, or null when the command alone says it. */
export function hintText({ install, host } = {}) {
	if (host === "installer" || host === "desktop") {
		return ko("Close CozyClay and open it again. It starts the newest version each time it opens (internet needed).",
			"CozyClay를 닫고 다시 여세요. 열 때마다 최신 버전으로 시작해요 (인터넷 필요).",
			"请关闭 CozyClay 后重新打开。每次打开都会启动最新版本（需要联网）。");
	}
	if (host === "store") return ko("Update CozyClay in the store you installed it from.", "CozyClay를 설치한 스토어에서 업데이트하세요.", "请在安装 CozyClay 的应用商店中更新。");
	if (install === "npx") {
		return ko("Quit CozyClay in the terminal (Ctrl+C) and run `npx cozyclay@latest` (internet needed). Closing the browser tab alone keeps the old version running.",
			"터미널에서 CozyClay를 종료(Ctrl+C)하고 `npx cozyclay@latest`를 실행하세요 (인터넷 필요). 브라우저 탭만 닫으면 옛 버전이 계속 돌아가요.",
			"请在终端中退出 CozyClay（Ctrl+C），然后运行 `npx cozyclay@latest`（需要联网）。只关闭浏览器标签页，旧版本会继续运行。");
	}
	if (install === "local") {
		return ko("CozyClay is installed in a project folder. Quit it, run this command in that folder, then start it again.",
			"CozyClay가 프로젝트 폴더에 설치되어 있어요. 종료하고 그 폴더에서 이 명령을 실행한 뒤 다시 시작하세요.",
			"CozyClay 安装在某个项目文件夹中。请退出它，在该文件夹中运行此命令，然后重新启动。");
	}
	if (install === "other") {
		return ko("Quit CozyClay and start it again the way you installed it, with cozyclay@latest in place of cozyclay.",
			"CozyClay를 종료하고 설치했던 방법 그대로 다시 시작하세요. 이때 cozyclay 대신 cozyclay@latest를 쓰세요.",
			"请退出 CozyClay，并按安装时的方式重新启动，把 cozyclay 换成 cozyclay@latest。");
	}
	return null;
}
