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
  <a href="https://cozyclay.org"><img src="../../docs/images/readme-hero.gif" alt="左：在 CozyClay 3.3 里排好的夜间追逐戏。右：据此生成的 Seedance 2.5 成片。" width="100%"></a>
  <br>
  <sub><b>左：</b>CozyClay 3.3 预演。<b>右：</b>据此生成的 Seedance 2.5 成片。</sub>
</p>

<table>
  <tr>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-stones.gif" alt="踩石过河：上为预演，下为 Seedance 2.5 成片" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-wheelbarrow.gif" alt="推车上坡：上为预演，下为 Seedance 2.5 成片" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-subway.gif" alt="地铁霹雳舞：上为预演，下为 Seedance 2.5 成片" width="100%"></a></td>
  </tr>
  <tr>
    <td align="center"><sub>踩石过河</sub></td>
    <td align="center"><sub>推车上坡</sub></td>
    <td align="center"><sub>地铁霹雳舞</sub></td>
  </tr>
</table>

<p align="center"><sub>上：预演。下：成片。完整片段见 <a href="https://cozyclay.org">cozyclay.org</a>。</sub></p>

## 快速开始

需要 Node.js 22.19 或更高版本以及 Chromium 浏览器。以下命令会打开编辑器。

```sh
npx cozyclay
```

想让编程智能体搭建场景并实时查看，请添加插件。

```sh
# Claude Code
claude plugin marketplace add HaD0Yun/CozyClay
claude plugin install cozyclay@cozyclay

# Codex
codex plugin marketplace add HaD0Yun/CozyClay
codex plugin add cozyclay@cozyclay
```

用一个 Three.js 文件构建场景，每次保存后都能在编辑器中查看。调整相机轨道和剪辑点，将整个时间轴导出为视频或深度视频。

在仓库根目录使用 Node.js 22.19 或更高版本运行以下命令。

```sh
npm ci
npm run dev
```

打开 <http://127.0.0.1:5180/scene/>。请只在 `scene/content.js` 中使用可信代码。如需连接外部智能体，请在另一个终端运行以下命令，并将输出的配置添加到客户端。

```sh
node bin/scene/cli.mjs config --port 5180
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

## 智能体技能

插件会在项目目录运行 `npx cozyclay mcp`，保存场景之前不会打开端口。 [`plugins/cozyclay`](../../plugins/cozyclay) · [`.agents/plugins`](../../.agents/plugins/marketplace.json) · [`INSTALL_FOR_AGENTS.md`](../../INSTALL_FOR_AGENTS.md)

## License

AGPL-3.0-or-later。参见 [`LICENSE`](../../LICENSE)、[`LICENSING.md`](../../LICENSING.md) 和
[`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md)。由 [Doyun Ha](https://github.com/HaD0Yun) 制作。
