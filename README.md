<p align="center">
  <img src="docs/images/cozyclay-banner-readme.jpg" alt="CozyClay" width="100%">
</p>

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

<h1 align="center">Block the shot in 3D, then generate it</h1>

<p align="center">
  Free, open source previs. Tell the agent the scene, set the camera and cuts,<br>
  then export a reference the AI video model follows.
</p>

<p align="center">
  <a href="#quick-start"><b>Install CozyClay</b></a> ·
  <a href="https://cozyclay.org">cozyclay.org</a> ·
  <a href="https://discord.gg/CDKmnABgMk">Discord</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

> **This repository is the open source 3D Studio** (block, pose, camera and cuts in the browser).
> **CozyClay Desktop** (the Mac app with the canvas, agent and AI video accounts) is a separate product and is not developed here.
> Desktop questions, bugs and Early Access: **[join the Discord](https://discord.gg/CDKmnABgMk)**.

<p align="center">
  <a href="LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
</p>

<p align="center">
  <img src="docs/images/readme/editor-4.gif" alt="The CozyClay 4.0 editor: a truck drives along a drawn path while the camera rides its rail" width="100%">
  <br>
  <sub>The 4.0 editor. A truck and the camera, each on its own path, with the shot camera's picture at the bottom.</sub>
</p>

<p align="center">
  <img src="docs/images/readme/scenes-4.gif" alt="Eight moving scenes: a chess move, a galaxy, a steam train, jellyfish, a bonsai, a space greenhouse, an eye behind a porthole, folded sweaters" width="100%">
  <br>
  <sub>Scenes a coding agent wrote in CozyClay 4.0. Each one is a single Three.js file.</sub>
</p>

## How it works

1. **Tell your agent the scene.** Claude Code, Codex or any MCP client writes it as one Three.js file. Every save appears in the open editor.
2. **Take over by hand.** Move things, pose characters, draw the camera's path and set the cuts. Your changes are kept beside the file and survive the agent's next rewrite.
3. **Export the reference.** The whole timeline as video, depth, or blur and mosaic (mp4). Give it to a video model such as Seedance.

<p align="center">
  <a href="https://cozyclay.org"><img src="docs/images/readme-hero.gif" alt="Left: a night chase blocked in CozyClay 3.3. Right: the Seedance 2.5 take made from it." width="100%"></a>
  <br>
  <sub><b>Left:</b> CozyClay 3.3 previs. <b>Right:</b> the Seedance 2.5 take made from it.</sub>
</p>

## Quick start

<!-- 4.0 release: remove this note and put npm first (docs/releasing.md) -->
> **4.0 is not on npm yet.** This page describes 4.0. Until it is released, `npx cozyclay` installs 3.3.10 and the plugins below do not start. Run it from source to use 4.0 today.

You need Node.js 22.19 or newer and a Chromium browser.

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

Then ask for a scene:

```text
Make a three-shot scene of a lighthouse in a storm, and give me the link to the editor.
```

Scene code runs in your browser. Only open files you trust.

### From npm, once 4.0 is released

```sh
npx cozyclay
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
