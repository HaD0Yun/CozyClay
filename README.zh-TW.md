<p align="center">
  <img src="docs/images/cozyclay-banner-readme.jpg" alt="CozyClay" width="100%">
</p>

<p align="center">
  <a href="README.md">English</a> ·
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
  <a href="https://discord.gg/HFmXEPnv95">Discord</a> ·
  <a href="CHANGELOG.md">更新紀錄</a>
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
  <a href="https://discord.gg/HFmXEPnv95"><img alt="Discord" src="https://img.shields.io/badge/discord-join-5865F2?logo=discord&logoColor=white"></a>
</p>

<p align="center">
  <a href="https://cozyclay.org"><img src="docs/images/readme-hero.gif" alt="左：在 CozyClay 3.3 裡排好的夜間追逐戲。右：據此生成的 Seedance 2.5 成片。" width="100%"></a>
  <br>
  <sub><b>左：</b>CozyClay 3.3 預演。<b>右：</b>據此生成的 Seedance 2.5 成片。</sub>
</p>

<table>
  <tr>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-stones.gif" alt="踩石過河：上為預演，下為 Seedance 2.5 成片" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-wheelbarrow.gif" alt="推車上坡：上為預演，下為 Seedance 2.5 成片" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-subway.gif" alt="地鐵霹靂舞：上為預演，下為 Seedance 2.5 成片" width="100%"></a></td>
  </tr>
  <tr>
    <td align="center"><sub>踩石過河</sub></td>
    <td align="center"><sub>推車上坡</sub></td>
    <td align="center"><sub>地鐵霹靂舞</sub></td>
  </tr>
</table>

<p align="center"><sub>上：預演。下：成片。完整片段請見 <a href="https://cozyclay.org">cozyclay.org</a>。</sub></p>

## 為什麼：一句文字提示裝不下整場戲

AI 影片每生成一次都要花錢，一次沒中就得再付一次。

所以先在 3D 裡把這些事定下來，在那裡改起來很便宜。影片模型拿到的是作為參考影片的鏡頭，
加上一段從場景讀出來的提示詞。它會照著你的走位調度走，而不是去猜。

| 提示詞說不清的事 | 在哪裡設定 |
| --- | --- |
| 每個人站在哪裡 | **Stage** |
| 他們怎麼動 | **Move** |
| 攝影機在哪裡 | **Shoot** |
| 什麼時候切 | **Shoot** |

## 運作方式：Stage、Move、Shoot、Export

一場戲從頭做到尾，順序和拍攝團隊一樣：搭場景、走戲、架機位，
最後交給影片模型。

<table>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-stage.gif" alt="Stage：代理搭出的小鎮廣場" width="100%"><br>
      <b>1. Stage</b><br>
      搭場景、定演員。告訴代理這裡有什麼，或自己擺方塊：建築、道具、燈光和方塊人演員。
    </td>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-move.gif" alt="Move：快遞員把包裹遞給麵包師傅" width="100%"><br>
      <b>2. Move</b><br>
      用一句話說清楚發生什麼事。代理把它變成動作，檢查腳是否踩穩、手是否握住拿著的東西，再放到時間軸上。道具會跟著演員一起動。
    </td>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-shoot.gif" alt="Shoot：一條時間軸上的三個鏡頭" width="100%"><br>
      <b>3. Shoot</b><br>
      決定觀眾看到什麼。在時間軸上加鏡頭，鋪一條讓攝影機沿著走的軌道，或讓它跟著某位演員，再透過鏡頭逐一構圖。
    </td>
  </tr>
</table>

**4. Export.** 把鏡頭交給影片模型。**File › Export** 可匯出三種檔案。按住 Alt
（Mac 上是 ⌥ Option）還能匯出關鍵影格包、深度與法線靜態圖、分鏡表以及 OTIO 剪接清單。

| Export | 得到什麼 |
| --- | --- |
| **AI video reference** | 一段加上馬賽克與模糊的參考影片，加上寫明每個鏡頭動作的提示詞，打包成一個 zip |
| **Depth** | 整條時間軸的深度影片，煙霧和玻璃也包含在內 |
| **Video** | 整條時間軸匯出為 mp4 |

## 3.3 新功能：鏡頭和剪接歸你，動作歸真人

影片模型會照抄參考裡出現的一切，連方塊人僵硬的姿勢也不例外。AI video
reference 匯出會把人偶藏起來，只保留鏡頭、剪接和走位調度，讓模型用自己自然的動作來演這場戲。

<p align="center">
  <img src="docs/images/readme/ref-3way.gif" alt="同一鏡頭的預演、AI video reference 與 Seedance 2.5 成片" width="100%">
  <br>
  <sub><b>預演</b> 在 CozyClay 裡完成 Stage、Move 和 Shoot · <b>AI video reference</b> 每四格一格輕度馬賽克，中間是流動的模糊 · <b>Seedance 2.5 成片</b> 同樣的鏡頭、同樣的剪接，人偶換成了真人</sub>
</p>

- **AI video reference（zip）。** 包含參考影片、寫明每個鏡頭運鏡與剪接點的 `prompt.txt`，以及資料形式的場景。搭場景的那個代理會寫下每個鏡頭裡發生什麼、在什麼時候發生。
- **模型來寫，引擎來做。** 描述動作就好。動作撰寫模型負責規劃，確定性引擎產生每一格，並檢查腳步滑動、接觸和平衡。跑步取自真人動作捕捉，跳躍遵循重力。
- **卡通風格的方塊人。** 角色是方塊人，以黑色描線的平面畫風呈現。Studio 開啟時舞台旁邊就是代理，你可以用自己的 ChatGPT、Claude 或 API 金鑰。
- **一切都能復原。** 每一次編輯，包括代理做的每個變更，都是一步復原。

3.3 的完整內容請見[更新紀錄](CHANGELOG.md)。

## 用 AI 導戲：你看著，代理搭場景

同一個場景可以從三個地方操控，在視埠裡即時可見。支援 ChatGPT、Anthropic、
OpenAI、Gemini、MiniMax、OpenRouter 和 CLIProxyAPI。

| 方式 | 啟動 | 適用於 |
| --- | --- | --- |
| **Agent panel** | 在 Studio 裡按 `Cmd/Ctrl+B` | 在視埠旁邊聊天，看著每個變更落地。用 ChatGPT 登入或使用自己的金鑰；身體動作也走同一個登入。 |
| **MCP server** | `npx -y cozyclay mcp` | Claude Desktop、Claude Code、Cursor 或任何 MCP 用戶端。代理直接編輯你已開啟的 Studio 裡的場景。 |
| **Terminal** | `cclay live status --wait` | 在 shell 裡操控執行中 Studio 的程式設計代理，輸入輸出都是 JSON。 |

```json
{ "mcpServers": { "cozyclay": { "command": "npx", "args": ["-y", "cozyclay", "mcp"] } } }
```

## 快速開始

```bash
npx cozyclay
```

安裝就這一步。需要 Node.js 22.19 或更新版本，以及一個 Chromium 核心的瀏覽器。不需要
GPU、Python，也不用下載模型。Studio 會在 `http://127.0.0.1:5180/app/` 開啟。

**沒用過終端機？** 直接下載應用程式。第一次啟動會下載 CozyClay，可能需要幾分鐘。

- [CozyClay for macOS](https://github.com/HaD0Yun/cozyclay-releases/releases/latest/download/CozyClay.dmg)（Apple 晶片與 Intel，macOS 12 或更新版本）
- [CozyClay for Windows](https://github.com/HaD0Yun/CozyClay/releases/download/windows-installer/CozyClay-Setup.exe)（如果 Windows 顯示「Windows 已保護您的電腦」，請點「其他資訊」，再點「仍要執行」）

> **想讓 AI 代理幫你安裝？** 把這個儲存庫連結交給它。安裝說明在
> [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md)。

<details>
<summary><b>更新</b></summary>

- 有新版本發布時，終端機會印出一行提示，Studio 頂端列會出現 **Update** 標籤（原始碼複製只有那行提示）。它們會給出適合你安裝和啟動 CozyClay 方式的那一步：

  | 安裝方式 | 操作 |
  |---|---|
  | `npx cozyclay` | 結束後執行 `npx cozyclay@latest` |
  | `npm install -g cozyclay` | 點標籤裡的 **Update now**，或執行 `npm install -g cozyclay@latest` |
  | 在專案裡 `npm install cozyclay` | 在該專案裡執行 `npm update cozyclay` |
  | 安裝程式或桌面應用程式 | 關閉 CozyClay 後重新開啟 |
  | 應用程式商店版本 | 在商店裡更新 |
  | 原始碼複製 | `git pull` |
  | 其他方式 | 照原本的安裝方式，用 `cozyclay@latest` 重新啟動 |

- 用 `npm install -g cozyclay` 安裝後，**Update now** 會向 registry 查詢最新版本並安裝。**Restart now** 在同一個終端機裡啟動新版本。如果 CozyClay 無法從 Studio 重新啟動，標籤會說明並給出要執行的指令。
- 在 Windows 上，標籤會顯示一條可複製的指令。那裡刻意關閉了一鍵更新。
- `cclay update` 會在終端機裡全域安裝最新版本。
- 只想在這次啟動時關閉檢查，用 `--no-update-check` 或 `COZYCLAY_NO_UPDATE_CHECK=1`。永久關閉用 `cclay update --off`，重新開啟用 `cclay update --on`。

</details>

<details>
<summary><b>從原始碼執行</b></summary>

```bash
git clone https://github.com/HaD0Yun/CozyClay.git && cd CozyClay
npm install
npm run dev     # http://127.0.0.1:5180/app/
npm test
```

貢獻規則在 [`AGENTS.md`](AGENTS.md)。請向 `main` 提出拉取請求。第一次貢獻的人請在自己的拉取請求下留言，簽署 [CLA](CLA.md)。

</details>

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
| [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md) | 寫給 AI 代理的安裝、執行與連線說明 |
| [`docs/agent-cli.md`](docs/agent-cli.md) | `cclay live`、模型供應商、工作階段 |
| [`mcp/README.md`](mcp/README.md) | MCP 工具與即時協定 |
| [`docs/studio-ui-ia.md`](docs/studio-ui-ia.md) | 每個控制項及其位置 |
| [`docs/motion3-agent-guide.md`](docs/motion3-agent-guide.md) | 舊動作引擎（MCP、`cclay live`、`COZYCLAY_MOTION_ENGINE=old`）：動作規格、編譯與 QA |
| [`docs/privacy.md`](docs/privacy.md) | 匿名遙測及關閉方式（`cclay telemetry off`） |
| [`AGENTS.md`](AGENTS.md) | 貢獻規則 |

## 代理技能

本儲存庫在 [`.agents/plugins/`](.agents/plugins/marketplace.json) 下附帶一個不綁定特定代理的外掛市集：包括瀏覽器預演（走位調度、擺姿勢、鏡頭、剪接）和從程式設計代理操控 CozyClay MCP 的技能，還有一個執行 `npx -y cozyclay mcp` 的 `.mcp.json`。

在支援 `.agents/plugins` 的代理裡，把本儲存庫加為外掛市集，再從中安裝 `cozyclay` 外掛。對於讀取 Claude Code 或 Codex 清單的主機，同一個外掛也放在 [`plugins/cozyclay`](plugins/cozyclay)（例如 `/plugin install cozyclay --marketplace HaD0Yun/CozyClay`）。適用於任何代理的詳細安裝與執行說明仍在 [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md)。

## 排出你的第一個鏡頭

免費、開源，一分鐘內就能在瀏覽器裡跑起來：`npx cozyclay`。
有問題或想分享成片，請到 [Discord](https://discord.gg/HFmXEPnv95)。發現 bug 或想要新功能？
[開一個 issue](https://github.com/HaD0Yun/CozyClay/issues)。

## License

AGPL-3.0-or-later。請見 [`LICENSE`](LICENSE)、[`LICENSING.md`](LICENSING.md) 和
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md)。由 [NomaDamas](https://github.com/NomaDamas) 的
[Doyun](https://github.com/HaD0Yun) 製作。
