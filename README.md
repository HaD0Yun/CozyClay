<p align="center">
  <b>English</b> ·
  <a href="docs/i18n/README.ko.md">한국어</a> ·
  <a href="docs/i18n/README.ja.md">日本語</a> ·
  <a href="docs/i18n/README.zh-CN.md">简体中文</a> ·
  <a href="docs/i18n/README.zh-TW.md">繁體中文</a> ·
  <a href="docs/i18n/README.es.md">Español</a> ·
  <a href="docs/i18n/README.fr.md">Français</a> ·
  <a href="docs/i18n/README.de.md">Deutsch</a> ·
  <a href="docs/i18n/README.pt-BR.md">Português (BR)</a> ·
  <a href="docs/i18n/README.ru.md">Русский</a>
</p>

<h1 align="center">CozyClay</h1>

<h3 align="center">The 3D environment made for coding agents</h3>

<p align="center">
  <b>A Three.js editor with a built-in MCP server.</b><br>
  Tell Claude Code or Codex a scene. It writes one Three.js file, and you watch it appear.<br>
  Move things by hand, set the camera and cuts, and export the film. Free and open source.
</p>

<p align="center">
  <a href="#quick-start"><b>Install CozyClay</b></a> ·
  <a href="#benchmark-1000-tasks-against-blender">Benchmark</a> ·
  <a href="https://cozyclay.org">cozyclay.org</a> ·
  <a href="https://discord.gg/CDKmnABgMk">Discord</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
</p>

<p align="center">
  <img src="docs/images/readme/agent-builds.webp" alt="A coding agent builds a lighthouse in a storm, one save at a time." width="100%">
  <br>
  <sub>A coding agent builds a lighthouse in a storm, one save at a time.</sub>
</p>

> **This repository is the open source 3D Studio** (block, pose, camera and cuts in the browser).
> **CozyClay Desktop** (the Mac app with the canvas, agent and AI video accounts) is a separate product and is not developed here.
> Desktop questions, bugs and Early Access: **[join the Discord](https://discord.gg/CDKmnABgMk)**.

## How it works

1. **Tell your agent the scene.** Claude Code, Codex or any MCP client writes it as one Three.js file. Every save appears in the open editor. Over MCP or the CLI it can also set shots, move objects and export.
2. **Take over by hand.** Move things, pose characters, draw the camera's path and set the cuts. Your changes are kept beside the file and survive the agent's next rewrite.
3. **Export the reference.** The whole timeline as video, depth, or blur and mosaic (mp4). Give it to a video model such as Seedance.

<p align="center">
  <img src="docs/images/readme/hand-edit.webp" alt="Move the boat by hand, then let the agent rewrite the code. The boat stays where you put it." width="100%">
  <br>
  <sub>Move the boat by hand, then let the agent rewrite the code. The boat stays where you put it.</sub>
</p>

<p align="center">
  <img src="docs/images/readme/agent-scenes.webp" alt="Written by a coding agent in CozyClay 4.0. Each scene is one Three.js file." width="100%">
  <br>
  <sub>Written by a coding agent in CozyClay 4.0. Each scene is one Three.js file.</sub>
</p>

## Benchmark: 1,000 tasks against Blender

**On a typical task, 2.7x faster than Blender's official MCP.** The same coding agent got the same 1,000 requests in Blender, in plain three.js and in CozyClay.

<p align="center">
  <a href="https://had0yun.github.io/cozyclay-bench/"><img src="https://raw.githubusercontent.com/HaD0Yun/cozyclay-bench/main/overview.webp" alt="A squid's eye at a submarine window, a green tent and a rainy mudroom, made in Blender, three.js and CozyClay. Blender took 343, 232 and 392 seconds. CozyClay took 118, 82 and 149." width="100%"></a>
  <br>
  <sub>Three of the 1,000 tasks, with the time each one took.</sub>
</p>

| | Blender (official MCP) | three.js | CozyClay |
|---|---:|---:|---:|
| Average time for a task | 302 s | 140 s | **102 s** |
| Average output tokens | 27,479 | 16,609 | **10,879** |

Blender made the better picture more often: 522 tasks to 171, with the rest alike or split.

**[Browse all 1,000 tasks](https://had0yun.github.io/cozyclay-bench/)** · [Data, method and limits](https://github.com/HaD0Yun/cozyclay-bench)

## Quick start

You need Node.js 22.19 or newer and a Chromium browser.

### From npm

```sh
npx cozyclay@4
```

This opens `scene/content.js` of the folder you are in, or the example. The plugin lets your agent build the scene while you watch.

```sh
# Claude Code
claude plugin marketplace add HaD0Yun/CozyClay
claude plugin install cozyclay@cozyclay

# Codex
codex plugin marketplace add HaD0Yun/CozyClay
codex plugin add cozyclay@cozyclay
```

Then ask for a scene:

```text
Make a three-shot scene of a lighthouse in a storm, and give me the link to the editor.
```

Scene code runs in your browser. Only open files you trust.

### From source

```sh
git clone https://github.com/HaD0Yun/CozyClay.git
cd CozyClay
npm ci
npm run build:scene
node bin/cozyclay.mjs
```

This opens the example scene. To build your own, go to your project folder and connect your agent to the checkout.

```sh
# Claude Code
claude mcp add cozyclay -- node /path/to/CozyClay/bin/cozyclay.mjs mcp

# Codex
codex mcp add cozyclay -- node /path/to/CozyClay/bin/cozyclay.mjs mcp
```

Published apps may differ from this branch. [macOS](https://github.com/HaD0Yun/cozyclay-releases/releases/latest/download/CozyClay.dmg) · [Windows](https://github.com/HaD0Yun/CozyClay/releases/download/windows-installer/CozyClay-Setup.exe) · [npm](https://www.npmjs.com/package/cozyclay)

## Guides

| Read | For |
| --- | --- |
| [Greybox to AI video](https://cozyclay.org/greybox-to-video/) | Why a grey blockout is the most reliable input for a video model, and the block-then-generate loop |
| [Seedance 2.5 camera control](https://cozyclay.org/seedance-camera-control/) | Getting the same camera on every take with a reference clip |
| [Previs software compared](https://cozyclay.org/previs-software/) | Free, open source and browser-based previs tools side by side |
| [Camera control for AI video](https://cozyclay.org/ai-camera-control/) | Why camera prompts drift and what the models actually accept |

## Docs

| Read | For |
| --- | --- |
| [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md) | Install, run and connect, written for AI agents |
| [`docs/agent-cli.md`](docs/agent-cli.md) | `cclay scene` |
| [`mcp/README.md`](mcp/README.md) | MCP tools and the live protocol |
| [`scene/README.md`](scene/README.md) | `cclay-scene` |
| [`docs/privacy.md`](docs/privacy.md) | Anonymous telemetry and how to turn it off (`cclay telemetry off`) |

Contribution rules are in [`AGENTS.md`](AGENTS.md). Open pull requests against `main`. First-time contributors sign the [CLA](CLA.md) by commenting on their pull request.

## License

AGPL-3.0-or-later. See [`LICENSE`](LICENSE), [`LICENSING.md`](LICENSING.md) and
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md). Made by [Doyun Ha](https://github.com/HaD0Yun).
