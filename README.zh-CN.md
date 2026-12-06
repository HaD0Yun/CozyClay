<p align="center">
  <img src="docs/images/cozyclay-banner-readme.jpg" alt="CozyClay" width="100%">
</p>

<p align="center">
  <a href="README.md">English</a> ·
  <a href="README.ko.md">한국어</a> ·
  <a href="README.ja.md">日本語</a> ·
  <b>简体中文</b> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.pt-BR.md">Português (BR)</a> ·
  <a href="README.ru.md">Русский</a>
</p>

<h1 align="center">先在 3D 里排好镜头，再去生成</h1>

<p align="center">
  免费、开源的预演工具。把场景告诉智能体，定好镜头和剪辑点，<br>
  再导出一份 AI 视频模型会照着走的参考。
</p>

<p align="center">
  <a href="#快速开始"><b>安装 CozyClay</b></a> ·
  <a href="https://cozyclay.org">cozyclay.org</a> ·
  <a href="https://discord.gg/HFmXEPnv95">Discord</a> ·
  <a href="CHANGELOG.md">更新日志</a>
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
  <a href="https://discord.gg/HFmXEPnv95"><img alt="Discord" src="https://img.shields.io/badge/discord-join-5865F2?logo=discord&logoColor=white"></a>
</p>

<p align="center">
  <a href="https://cozyclay.org"><img src="docs/images/readme-hero.gif" alt="左：在 CozyClay 3.3 里排好的夜间追逐戏。右：据此生成的 Seedance 2.5 成片。" width="100%"></a>
  <br>
  <sub><b>左：</b>CozyClay 3.3 预演。<b>右：</b>据此生成的 Seedance 2.5 成片。</sub>
</p>

<table>
  <tr>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-stones.gif" alt="踩石过河：上为预演，下为 Seedance 2.5 成片" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-wheelbarrow.gif" alt="推车上坡：上为预演，下为 Seedance 2.5 成片" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-subway.gif" alt="地铁霹雳舞：上为预演，下为 Seedance 2.5 成片" width="100%"></a></td>
  </tr>
  <tr>
    <td align="center"><sub>踩石过河</sub></td>
    <td align="center"><sub>推车上坡</sub></td>
    <td align="center"><sub>地铁霹雳舞</sub></td>
  </tr>
</table>

<p align="center"><sub>上：预演。下：成片。完整片段见 <a href="https://cozyclay.org">cozyclay.org</a>。</sub></p>

## 为什么：一句文字提示装不下整场戏

AI 视频每生成一条都要花钱，一次没中就得再付一次。

所以先在 3D 里把这些事定下来，在那里改起来很便宜。视频模型拿到的是作为参考视频的镜头，
加上一段从场景里读出来的提示词。它会照着你的调度走，而不是去猜。

| 提示词说不清的事 | 在哪里设定 |
| --- | --- |
| 每个人站在哪里 | **Stage** |
| 他们怎么动 | **Move** |
| 摄像机在哪里 | **Shoot** |
| 什么时候切 | **Shoot** |

## 工作方式：Stage、Move、Shoot、Export

一场戏从头做到尾，顺序和摄制组一样：搭场景、走戏、架机位，
最后交给视频模型。

<table>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-stage.gif" alt="Stage：智能体搭出的小镇广场" width="100%"><br>
      <b>1. Stage</b><br>
      搭场景、定演员。告诉智能体这里有什么，或者自己摆方块：建筑、道具、灯光和方块人演员。
    </td>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-move.gif" alt="Move：快递员把包裹递给面包师" width="100%"><br>
      <b>2. Move</b><br>
      用一句话说清发生了什么。智能体把它变成动作，检查脚是否踩稳、手是否握住所拿的东西，再放到时间线上。道具会跟着演员一起动。
    </td>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-shoot.gif" alt="Shoot：一条时间线上的三个镜头" width="100%"><br>
      <b>3. Shoot</b><br>
      决定观众看到什么。在时间线上加镜头，铺一条让摄像机沿着走的轨道，或者让它跟住某个演员，再透过镜头逐个构图。
    </td>
  </tr>
</table>

**4. Export.** 把镜头交给视频模型。**File › Export** 能导出三种文件。按住 Alt
（Mac 上是 ⌥ Option）还能导出关键帧包、深度和法线静帧、分镜表以及 OTIO 剪辑列表。

| Export | 得到什么 |
| --- | --- |
| **AI video reference** | 一段加了马赛克和模糊的参考视频，加上写明每个镜头动作的提示词，打包成一个 zip |
| **Depth** | 整条时间线的深度视频，烟雾和玻璃也包括在内 |
| **Video** | 整条时间线导出为 mp4 |

## 3.3 新功能：镜头和剪辑归你，动作归真人

视频模型会照搬参考里出现的一切，连方块人僵硬的姿势也不例外。AI video
reference 导出会把人偶藏起来，只保留镜头、剪辑和调度，让模型用自己自然的动作来演这场戏。

<p align="center">
  <img src="docs/images/readme/ref-3way.gif" alt="同一镜头的预演、AI video reference 和 Seedance 2.5 成片" width="100%">
  <br>
  <sub><b>预演</b> 在 CozyClay 里完成 Stage、Move 和 Shoot · <b>AI video reference</b> 每四帧一帧轻度马赛克，中间是流动的模糊 · <b>Seedance 2.5 成片</b> 同样的镜头、同样的剪辑，人偶换成了真人</sub>
</p>

- **AI video reference（zip）。** 包含参考视频、写明每个镜头运镜和剪辑点的 `prompt.txt`，以及数据形式的场景。搭场景的那个智能体会写下每个镜头里发生什么、在什么时候发生。
- **模型来写，引擎来做。** 描述动作即可。动作编写模型负责规划，确定性引擎生成每一帧，并检查脚步滑移、接触和平衡。跑步取自真人动作捕捉，跳跃遵循重力。
- **卡通风格的方块人。** 角色是方块人，用黑色描线的平面画风呈现。Studio 打开时舞台旁边就是智能体，你可以用自己的 ChatGPT、Claude 或 API 密钥。
- **一切都能撤销。** 每一次编辑，包括智能体做的每个改动，都是一步撤销。

3.3 的全部内容见[更新日志](CHANGELOG.md)。

## 用 AI 导戏：你看着，智能体搭场景

同一个场景可以从三个地方操控，视口里实时可见。支持 ChatGPT、Anthropic、
OpenAI、Gemini、MiniMax、OpenRouter 和 CLIProxyAPI。

| 方式 | 启动 | 适用于 |
| --- | --- | --- |
| **Agent panel** | 在 Studio 里按 `Cmd/Ctrl+B` | 在视口旁边聊天，看着每个改动落地。用 ChatGPT 登录或使用自己的密钥；身体动作也走同一个登录。 |
| **MCP server** | `npx -y cozyclay mcp` | Claude Desktop、Claude Code、Cursor 或任何 MCP 客户端。智能体直接编辑你已打开的 Studio 里的场景。 |
| **Terminal** | `cclay live status --wait` | 在 shell 里操控运行中 Studio 的编程智能体，输入输出都是 JSON。 |

```json
{ "mcpServers": { "cozyclay": { "command": "npx", "args": ["-y", "cozyclay", "mcp"] } } }
```

## 快速开始

```bash
npx cozyclay
```

安装就这一步。需要 Node.js 22.19 或更高版本，以及一个 Chromium 内核的浏览器。不需要
GPU、Python，也不用下载模型。Studio 会在 `http://127.0.0.1:5180/app/` 打开。

**没用过终端？** 直接下载应用。首次启动会下载 CozyClay，可能需要几分钟。

- [CozyClay for macOS](https://github.com/HaD0Yun/cozyclay-releases/releases/latest/download/CozyClay.dmg)（Apple 芯片和 Intel，macOS 12 或更高版本）
- [CozyClay for Windows](https://github.com/HaD0Yun/CozyClay/releases/download/windows-installer/CozyClay-Setup.exe)（如果 Windows 提示“Windows 已保护你的电脑”，点“更多信息”，再点“仍要运行”）

> **想让 AI 智能体帮你装？** 把这个仓库链接给它。安装说明在
> [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md)。

<details>
<summary><b>更新</b></summary>

- 有新版本发布时，终端会打印一行提示，Studio 顶栏会出现 **Update** 标签（源码克隆只有那行提示）。它们会给出适合你安装和启动 CozyClay 方式的那一步：

  | 安装方式 | 操作 |
  |---|---|
  | `npx cozyclay` | 退出后运行 `npx cozyclay@latest` |
  | `npm install -g cozyclay` | 点标签里的 **Update now**，或运行 `npm install -g cozyclay@latest` |
  | 在项目里 `npm install cozyclay` | 在该项目里运行 `npm update cozyclay` |
  | 安装程序或桌面应用 | 关闭 CozyClay 后重新打开 |
  | 应用商店版本 | 在商店里更新 |
  | 源码克隆 | `git pull` |
  | 其他方式 | 按原来的安装方式，用 `cozyclay@latest` 重新启动 |

- 用 `npm install -g cozyclay` 安装后，**Update now** 会向 registry 查询最新版本并安装。**Restart now** 在同一个终端里启动新版本。如果 CozyClay 无法从 Studio 重启，标签会说明并给出要运行的命令。
- 在 Windows 上，标签会显示一条可复制的命令。那里有意关闭了一键更新。
- `cclay update` 会在终端里全局安装最新版本。
- 只想在本次启动时关掉检查，用 `--no-update-check` 或 `COZYCLAY_NO_UPDATE_CHECK=1`。永久关闭用 `cclay update --off`，重新开启用 `cclay update --on`。

</details>

<details>
<summary><b>从源码运行</b></summary>

```bash
git clone https://github.com/HaD0Yun/CozyClay.git && cd CozyClay
npm install
npm run dev     # http://127.0.0.1:5180/app/
npm test
```

贡献规则在 [`AGENTS.md`](AGENTS.md)。请向 `main` 提交拉取请求。首次贡献者请在自己的拉取请求下留言，签署 [CLA](CLA.md)。

</details>

## 指南

| 阅读 | 内容 |
| --- | --- |
| [Greybox to AI video](https://cozyclay.org/greybox-to-video/) | 为什么灰模是视频模型最可靠的输入，以及先排后生成的流程 |
| [Seedance 2.5 camera control](https://cozyclay.org/seedance-camera-control/) | 用参考片段让每条成片都得到同一个镜头 |
| [Previs software compared](https://cozyclay.org/previs-software/) | 免费、开源和浏览器端预演工具横向对比 |
| [Camera control for AI video](https://cozyclay.org/ai-camera-control/) | 镜头提示词为什么会跑偏，以及模型实际接受什么 |

## 文档

| 阅读 | 内容 |
| --- | --- |
| [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md) | 写给 AI 智能体的安装、运行和连接说明 |
| [`docs/agent-cli.md`](docs/agent-cli.md) | `cclay live`、模型提供方、会话 |
| [`mcp/README.md`](mcp/README.md) | MCP 工具与实时协议 |
| [`docs/studio-ui-ia.md`](docs/studio-ui-ia.md) | 每个控件及其位置 |
| [`docs/motion3-agent-guide.md`](docs/motion3-agent-guide.md) | 旧动作引擎（MCP、`cclay live`、`COZYCLAY_MOTION_ENGINE=old`）：动作规格、编译与 QA |
| [`docs/privacy.md`](docs/privacy.md) | 匿名遥测及关闭方法（`cclay telemetry off`） |
| [`AGENTS.md`](AGENTS.md) | 贡献规则 |

## 智能体技能

本仓库在 [`.agents/plugins/`](.agents/plugins/marketplace.json) 下附带一个与智能体无关的插件市场：包括浏览器预演（调度、摆姿势、镜头、剪辑）和从编程智能体操控 CozyClay MCP 的技能，还有一个运行 `npx -y cozyclay mcp` 的 `.mcp.json`。

在支持 `.agents/plugins` 的智能体里，把本仓库添加为插件市场，然后从中安装 `cozyclay` 插件。对于读取 Claude Code 或 Codex 清单的宿主，同一个插件也放在 [`plugins/cozyclay`](plugins/cozyclay)（例如 `/plugin install cozyclay --marketplace HaD0Yun/CozyClay`）。适用于任何智能体的详细安装和运行说明仍在 [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md)。

## 排出你的第一个镜头

免费、开源，一分钟内就能在浏览器里跑起来：`npx cozyclay`。
有问题或想分享成片，请到 [Discord](https://discord.gg/HFmXEPnv95)。发现 bug 或想要新功能？
[提交 issue](https://github.com/HaD0Yun/CozyClay/issues)。

## License

AGPL-3.0-or-later。参见 [`LICENSE`](LICENSE)、[`LICENSING.md`](LICENSING.md) 和
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md)。由 [NomaDamas](https://github.com/NomaDamas) 的
[Doyun](https://github.com/HaD0Yun) 制作。
