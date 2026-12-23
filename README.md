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
  <a href="https://cozyclay.org"><img src="docs/images/readme-hero.gif" alt="Left: a night chase blocked in CozyClay 3.3. Right: the Seedance 2.5 take made from it." width="100%"></a>
  <br>
  <sub><b>Left:</b> CozyClay 3.3 previs. <b>Right:</b> the Seedance 2.5 take made from it.</sub>
</p>

<table>
  <tr>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-stones.gif" alt="Stepping stones: previs above, Seedance 2.5 take below" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-wheelbarrow.gif" alt="Wheelbarrow ramp: previs above, Seedance 2.5 take below" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-subway.gif" alt="Subway breakdance: previs above, Seedance 2.5 take below" width="100%"></a></td>
  </tr>
  <tr>
    <td align="center"><sub>Stepping stones</sub></td>
    <td align="center"><sub>Wheelbarrow ramp</sub></td>
    <td align="center"><sub>Subway breakdance</sub></td>
  </tr>
</table>

<p align="center"><sub>Top: previs. Bottom: the take. Full clips on <a href="https://cozyclay.org">cozyclay.org</a>.</sub></p>

## Quick start

Needs Node.js 22.19 or newer and a Chromium browser. This opens `scene/content.js` of the folder you are in, or an example scene.

```sh
npx cozyclay
```

To let a coding agent build the scene while you watch, add the plugin.

```sh
# Claude Code
claude plugin marketplace add HaD0Yun/CozyClay
claude plugin install cozyclay@cozyclay

# Codex
codex plugin marketplace add HaD0Yun/CozyClay
codex plugin add cozyclay@cozyclay
```

Build a scene in one Three.js file. Watch each save in the editor, adjust the camera rails and cuts, and export the full timeline as video, depth or a blur and mosaic reference.

To run it from source instead, use the repository root.

```sh
npm ci
npm run dev
```

Open <http://127.0.0.1:5180/scene/>. Only load trusted code in `scene/content.js`. To connect an external agent, run the following command in a second terminal and add the printed configuration to your client.

```sh
node bin/scene/cli.mjs config --port 5180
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

## Agent skills

The plugin starts `npx cozyclay mcp` in the project directory and opens no port until a scene is saved. [`plugins/cozyclay`](plugins/cozyclay) · [`.agents/plugins`](.agents/plugins/marketplace.json) · [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md)

## License

AGPL-3.0-or-later. See [`LICENSE`](LICENSE), [`LICENSING.md`](LICENSING.md) and
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md). Made by [Doyun Ha](https://github.com/HaD0Yun).
