<p align="center">
  <img src="../../docs/images/cozyclay-banner-readme.jpg" alt="CozyClay" width="100%">
</p>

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

<h1 align="center">先在 3D 裡排好鏡頭，再去生成</h1>

<p align="center">
  免費、開源的預演工具。把場景告訴代理，定好鏡頭與剪接點，<br>
  再匯出一份 AI 影片模型會照著走的參考。
</p>

<p align="center">
  <a href="#快速開始"><b>安裝 CozyClay</b></a> ·
  <a href="https://cozyclay.org">cozyclay.org</a> ·
  <a href="https://discord.gg/CDKmnABgMk">Discord</a> ·
  <a href="../../CHANGELOG.md">更新紀錄</a>
</p>

> **本儲存庫是開源的 3D Studio** (在瀏覽器中搭場景、擺姿勢、設定鏡位與剪接點).
> **CozyClay Desktop** (具備畫布、代理與 AI 影片帳號的 Mac 應用程式) 是另一項產品，不在本儲存庫開發。
> Desktop 的問題、錯誤與 Early Access: **[請加入 Discord](https://discord.gg/CDKmnABgMk)**.

<p align="center">
  <a href="../../LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
</p>

<p align="center">
  <a href="https://cozyclay.org"><img src="../../docs/images/readme-hero.gif" alt="左：在 CozyClay 3.3 裡排好的夜間追逐戲。右：據此生成的 Seedance 2.5 成片。" width="100%"></a>
  <br>
  <sub><b>左：</b>CozyClay 3.3 預演。<b>右：</b>據此生成的 Seedance 2.5 成片。</sub>
</p>

<table>
  <tr>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-stones.gif" alt="踩石過河：上為預演，下為 Seedance 2.5 成片" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-wheelbarrow.gif" alt="推車上坡：上為預演，下為 Seedance 2.5 成片" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-subway.gif" alt="地鐵霹靂舞：上為預演，下為 Seedance 2.5 成片" width="100%"></a></td>
  </tr>
  <tr>
    <td align="center"><sub>踩石過河</sub></td>
    <td align="center"><sub>推車上坡</sub></td>
    <td align="center"><sub>地鐵霹靂舞</sub></td>
  </tr>
</table>

<p align="center"><sub>上：預演。下：成片。完整片段請見 <a href="https://cozyclay.org">cozyclay.org</a>。</sub></p>

## 快速開始

需要 Node.js 22.19 或更新版本以及 Chromium 瀏覽器。以下指令會開啟編輯器。

```sh
npx cozyclay
```

想讓程式代理建立場景並即時查看，請加入外掛。

```sh
# Claude Code
claude plugin marketplace add HaD0Yun/CozyClay
claude plugin install cozyclay@cozyclay

# Codex
codex plugin marketplace add HaD0Yun/CozyClay
codex plugin add cozyclay@cozyclay
```

用一個 Three.js 檔案建立場景，每次儲存後都能在編輯器中查看。調整攝影機軌道與剪接點，將整條時間軸匯出為影片或深度影片。

使用 Node.js 22.19 以上版本，在儲存庫根目錄執行下列指令。

```sh
npm ci
npm run dev
```

開啟 <http://127.0.0.1:5180/scene/>。請只在 `scene/content.js` 中使用可信任的程式碼。若要連接外部代理，請在另一個終端機執行下列指令，再將輸出的設定加到用戶端。

```sh
node bin/scene/cli.mjs config --port 5180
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

## 代理技能

外掛會在專案目錄執行 `npx cozyclay mcp`，儲存場景之前不會開啟連接埠。 [`plugins/cozyclay`](../../plugins/cozyclay) · [`.agents/plugins`](../../.agents/plugins/marketplace.json) · [`INSTALL_FOR_AGENTS.md`](../../INSTALL_FOR_AGENTS.md)

## License

AGPL-3.0-or-later。請見 [`LICENSE`](../../LICENSE)、[`LICENSING.md`](../../LICENSING.md) 和
[`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md)。由 [Doyun Ha](https://github.com/HaD0Yun) 製作。
