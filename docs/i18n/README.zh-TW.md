<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.ko.md">한국어</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <b>繁體中文</b> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.pt-BR.md">Português (BR)</a> ·
  <a href="README.ru.md">Русский</a>
</p>

<h1 align="center">CozyClay</h1>

<h3 align="center">為程式代理打造的 3D 環境</h3>

<p align="center">
  <b>內建 MCP 伺服器的 Three.js 編輯器。</b><br>
  把場景告訴 Claude Code 或 Codex，它會寫成一個 Three.js 檔案，你可以看著場景逐步出現。<br>
  親手移動物件，設定攝影機與剪接點，然後匯出影片。免費且開源。
</p>

<p align="center">
  <a href="#快速開始"><b>安裝 CozyClay</b></a> ·
  <a href="https://cozyclay.org">cozyclay.org</a> ·
  <a href="https://discord.gg/CDKmnABgMk">Discord</a> ·
  <a href="../../CHANGELOG.md">更新紀錄</a>
</p>

<p align="center">
  <a href="../../LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
</p>

<p align="center">
  <img src="../../docs/images/readme/agent-builds.webp" alt="程式代理一次次儲存，逐步搭建出暴風雨中的燈塔。" width="100%">
  <br>
  <sub>程式代理一次次儲存，逐步搭建出暴風雨中的燈塔。</sub>
</p>

> **本儲存庫是開源的 3D Studio** (在瀏覽器中搭場景、擺姿勢、設定鏡位與剪接點).
> **CozyClay Desktop** (具備畫布、代理與 AI 影片帳號的 Mac 應用程式) 是另一項產品，不在本儲存庫開發。
> Desktop 的問題、錯誤與 Early Access: **[請加入 Discord](https://discord.gg/CDKmnABgMk)**.

## 使用方式

1. **把場景告訴代理。** Claude Code、Codex 或任何 MCP 用戶端會把場景寫成一個 Three.js 檔案。每次儲存都會顯示在開啟的編輯器中。它也可以透過 MCP 或 CLI 設定鏡頭、移動物件和匯出。
2. **親手調整。** 移動物件、擺姿勢、畫攝影機路徑、設定剪接點。你的修改存在檔案旁邊，代理重寫程式碼後仍會保留。
3. **匯出參考。** 把整條時間軸匯出為影片、深度或模糊與馬賽克 (mp4)，交給 Seedance 等影片模型。

<p align="center">
  <img src="../../docs/images/readme/hand-edit.webp" alt="親手移動小船，再讓代理重寫程式碼，小船仍留在你放的位置。" width="100%">
  <br>
  <sub>親手移動小船，再讓代理重寫程式碼，小船仍留在你放的位置。</sub>
</p>

<p align="center">
  <img src="../../docs/images/readme/agent-scenes.webp" alt="程式代理在 CozyClay 4.0 中寫出的場景，每個都是一個 Three.js 檔案。" width="100%">
  <br>
  <sub>程式代理在 CozyClay 4.0 中寫出的場景，每個都是一個 Three.js 檔案。</sub>
</p>

## 快速開始

<!-- 4.0 release: remove this note and put npm first (docs/releasing.md) -->
> **4.0 尚未發布到 npm。** 本頁介紹的是 4.0。發布之前，`npx cozyclay` 安裝的是 3.3.10，下面的外掛也無法啟動。想現在使用 4.0，請從原始碼執行。

需要 Node.js 22.19 或更新版本，以及 Chromium 瀏覽器。

### 從原始碼執行

```sh
git clone https://github.com/HaD0Yun/CozyClay.git
cd CozyClay
npm ci
npm run build:scene
node bin/cozyclay.mjs
```

這會開啟範例場景。要製作自己的場景，請進入你的專案資料夾並連接代理。

```sh
# Claude Code
claude mcp add cozyclay -- node /path/to/CozyClay/bin/cozyclay.mjs mcp

# Codex
codex mcp add cozyclay -- node /path/to/CozyClay/bin/cozyclay.mjs mcp
```

接著描述你要的場景：

```text
做一個暴風雨中燈塔的三鏡頭場景，並把編輯器連結給我。
```

場景程式碼會在瀏覽器中執行，請只開啟你信任的檔案。

### 透過 npm 安裝（4.0 發布後）

```sh
npx cozyclay
```

這會開啟目前資料夾的 `scene/content.js`，沒有則開啟範例。加入外掛後，你可以看著代理搭建場景。

```sh
# Claude Code
claude plugin marketplace add HaD0Yun/CozyClay
claude plugin install cozyclay@cozyclay

# Codex
codex plugin marketplace add HaD0Yun/CozyClay
codex plugin add cozyclay@cozyclay
```

已發行的應用程式可能與此分支不同。 [macOS](https://github.com/HaD0Yun/cozyclay-releases/releases/latest/download/CozyClay.dmg) · [Windows](https://github.com/HaD0Yun/CozyClay/releases/download/windows-installer/CozyClay-Setup.exe) · [npm](https://www.npmjs.com/package/cozyclay)

## 指南

| 閱讀 | 內容 |
| --- | --- |
| [Greybox to AI video](https://cozyclay.org/greybox-to-video/) | 為什麼灰模是影片模型最可靠的輸入，以及先排再生成的流程 |
| [Seedance 2.5 camera control](https://cozyclay.org/seedance-camera-control/) | 用參考片段讓每次生成都得到同一個鏡頭 |
| [Previs software compared](https://cozyclay.org/previs-software/) | 免費、開源與瀏覽器端預演工具並列比較 |
| [Camera control for AI video](https://cozyclay.org/ai-camera-control/) | 鏡頭提示詞為什麼會跑掉，以及模型實際接受什麼 |

## 文件

| 閱讀 | 內容 |
| --- | --- |
| [`INSTALL_FOR_AGENTS.md`](../../INSTALL_FOR_AGENTS.md) | 寫給 AI 代理的安裝、執行與連線說明 |
| [`docs/agent-cli.md`](../agent-cli.md) | `cclay scene` |
| [`mcp/README.md`](../../mcp/README.md) | MCP 工具與即時協定 |
| [`scene/README.md`](../../scene/README.md) | `cclay-scene` |
| [`docs/privacy.md`](../privacy.md) | 匿名遙測及關閉方式（`cclay telemetry off`） |

貢獻規則在 [`AGENTS.md`](../../AGENTS.md)。請向 `main` 提出拉取請求。第一次貢獻的人請在自己的拉取請求下留言，簽署 [CLA](../../CLA.md)。

## License

AGPL-3.0-or-later。請見 [`LICENSE`](../../LICENSE)、[`LICENSING.md`](../../LICENSING.md) 和
[`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md)。由 [Doyun Ha](https://github.com/HaD0Yun) 製作。
