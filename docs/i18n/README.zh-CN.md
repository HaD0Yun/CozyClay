<p align="center">
  <img src="../../docs/images/cozyclay-banner-readme.jpg" alt="CozyClay" width="100%">
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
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
  <a href="https://discord.gg/CDKmnABgMk">Discord</a> ·
  <a href="../../CHANGELOG.md">更新日志</a>
</p>

> **本仓库是开源的 3D Studio** (在浏览器中搭场景、摆姿势、设置机位和剪辑点).
> **CozyClay Desktop** (带画布、智能体和 AI 视频账号的 Mac 应用) 是另一款产品，不在本仓库开发。
> Desktop 的问题、Bug 和 Early Access: **[请加入 Discord](https://discord.gg/CDKmnABgMk)**.

<p align="center">
  <a href="../../LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
</p>

<p align="center">
  <img src="../../docs/images/readme/editor-4.gif" alt="CozyClay 4.0 编辑器：卡车沿画好的路径行驶，摄影机沿轨道移动" width="100%">
  <br>
  <sub>4.0 编辑器。卡车和摄影机各自沿画好的路径移动，下方是拍摄摄影机的画面。</sub>
</p>

<p align="center">
  <img src="../../docs/images/readme/scenes-4.gif" alt="八个动态场景：一步棋、星系、蒸汽火车、水母、盆景、太空温室、舷窗后的眼睛、叠好的毛衣" width="100%">
  <br>
  <sub>编程智能体在 CozyClay 4.0 中写出的场景，每个都是一个 Three.js 文件。</sub>
</p>

## 使用方法

1. **把场景告诉智能体。** Claude Code、Codex 或任何 MCP 客户端会把场景写成一个 Three.js 文件。每次保存都会显示在打开的编辑器里。
2. **亲手调整。** 移动物体、摆姿势、画摄影机路径、设置剪辑点。你的改动保存在文件旁边，智能体重写代码后依然保留。
3. **导出参考。** 把整条时间线导出为视频、深度或模糊与马赛克 (mp4)，交给 Seedance 等视频模型。

<p align="center">
  <a href="https://cozyclay.org"><img src="../../docs/images/readme-hero.gif" alt="左：在 CozyClay 3.3 里排好的夜间追逐戏。右：据此生成的 Seedance 2.5 成片。" width="100%"></a>
  <br>
  <sub><b>左：</b>CozyClay 3.3 预演。<b>右：</b>据此生成的 Seedance 2.5 成片。</sub>
</p>

## 快速开始

<!-- 4.0 release: remove this note and put npm first (docs/releasing.md) -->
> **4.0 尚未发布到 npm。** 本页介绍的是 4.0。发布之前，`npx cozyclay` 安装的是 3.3.10，下面的插件也无法启动。想现在使用 4.0，请从源码运行。

需要 Node.js 22.19 或更高版本，以及 Chromium 浏览器。

### 从源码运行

```sh
git clone https://github.com/HaD0Yun/CozyClay.git
cd CozyClay
npm ci
npm run build:scene
node bin/cozyclay.mjs
```

这会打开示例场景。要制作自己的场景，请进入你的项目文件夹并连接智能体。

```sh
# Claude Code
claude mcp add cozyclay -- node /path/to/CozyClay/bin/cozyclay.mjs mcp

# Codex
codex mcp add cozyclay -- node /path/to/CozyClay/bin/cozyclay.mjs mcp
```

然后描述你要的场景：

```text
做一个暴风雨中灯塔的三镜头场景，并把编辑器链接给我。
```

场景代码会在浏览器中运行，请只打开你信任的文件。

### 通过 npm 安装（4.0 发布后）

```sh
npx cozyclay
```

这会打开当前文件夹的 `scene/content.js`，没有则打开示例。添加插件后，你可以看着智能体搭建场景。

```sh
# Claude Code
claude plugin marketplace add HaD0Yun/CozyClay
claude plugin install cozyclay@cozyclay

# Codex
codex plugin marketplace add HaD0Yun/CozyClay
codex plugin add cozyclay@cozyclay
```

已发布的应用可能与此分支不同。 [macOS](https://github.com/HaD0Yun/cozyclay-releases/releases/latest/download/CozyClay.dmg) · [Windows](https://github.com/HaD0Yun/CozyClay/releases/download/windows-installer/CozyClay-Setup.exe) · [npm](https://www.npmjs.com/package/cozyclay)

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
| [`INSTALL_FOR_AGENTS.md`](../../INSTALL_FOR_AGENTS.md) | 写给 AI 智能体的安装、运行和连接说明 |
| [`docs/agent-cli.md`](../agent-cli.md) | `cclay scene` |
| [`mcp/README.md`](../../mcp/README.md) | MCP 工具与实时协议 |
| [`scene/README.md`](../../scene/README.md) | `cclay-scene` |
| [`docs/privacy.md`](../privacy.md) | 匿名遥测及关闭方法（`cclay telemetry off`） |

贡献规则在 [`AGENTS.md`](../../AGENTS.md)。请向 `main` 提交拉取请求。首次贡献者请在自己的拉取请求下留言，签署 [CLA](../../CLA.md)。

## License

AGPL-3.0-or-later。参见 [`LICENSE`](../../LICENSE)、[`LICENSING.md`](../../LICENSING.md) 和
[`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md)。由 [Doyun Ha](https://github.com/HaD0Yun) 制作。
