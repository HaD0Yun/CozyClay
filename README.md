<p align="center">
  <img src="docs/images/cozyclay-logo.png" alt="CozyClay" width="340">
</p>

<p align="center">
  <b>English</b> ·
  <a href="README.ko.md">한국어</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.pt-BR.md">Português (BR)</a> ·
  <a href="README.ru.md">Русский</a>
</p>

<p align="center">
  <b>Make the scene first. Then make it a video.</b><br>
  <em>Open source previs in a browser tab: block the set, move the cast, cut the camera, hand the shot to an AI video model.</em>
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
  <a href="https://discord.gg/Hp9V5wwgjF"><img alt="Discord" src="https://img.shields.io/badge/discord-join-5865F2?logo=discord&logoColor=white"></a>
</p>

<p align="center">
  <a href="https://cozyclay.org/#try">Try it in the browser</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="INSTALL_FOR_AGENTS.md">Guide for AI agents</a> ·
  <a href="#docs">Docs</a> ·
  <a href="CHANGELOG.md">Changelog</a> ·
  <a href="https://discord.gg/Hp9V5wwgjF">Discord</a>
</p>

<table>
  <tr>
    <td width="50%"><video src="https://github.com/user-attachments/assets/00f28c2f-e8e2-43eb-b253-b6c2436e1818" controls muted width="100%"></video></td>
    <td width="50%"><video src="https://github.com/user-attachments/assets/4c9b1e29-4803-435c-8305-f2c899fb1c2c" controls muted width="100%"></video></td>
  </tr>
  <tr>
    <td align="center"><sub>Top: the greybox blocked in CozyClay. Bottom: the AI video made from it.</sub></td>
    <td align="center"><sub>Same idea, a parkour jump: the blocking holds the timing and the camera.</sub></td>
  </tr>
</table>

## Why

AI video costs money per take, and one miss means paying again. A text prompt cannot hold a
whole scene: where everyone stands, how they move, where the camera is, when it cuts.

CozyClay lets you make those decisions first, in 3D, where they are cheap to change. Then the video
model gets the shot as a first frame, a greybox reference clip and a prompt that describes the
real framing. It follows the blocking instead of guessing.

```mermaid
flowchart LR
  S["Stage<br/>set + cast"] --> M["Motion<br/>written + built"] --> C["Camera<br/>shots + cuts"] --> E["Export<br/>frame · clip · prompt"] --> V["AI video model"]
```

## Quick start

```bash
npx cozyclay
```

That is the whole install. You need Node.js 22.19 or newer and a Chromium browser. You do not need
a GPU, Python or a model download. The studio opens at `http://127.0.0.1:5180/app/`.

**Updating.**

- When a release is out, the terminal prints one line and the studio shows an **Update** chip in the top bar (a source clone gets the line only). They name the step that fits how you installed and started CozyClay:

  | Installed with | Step |
  |---|---|
  | `npx cozyclay` | Quit it and run `npx cozyclay@latest` |
  | `npm install -g cozyclay` | **Update now** in the chip, or `npm install -g cozyclay@latest` |
  | `npm install cozyclay` in a project | `npm update cozyclay` in that project |
  | the installer or the desktop app | Close CozyClay and open it again |
  | the store package | Update it in the store |
  | a source clone | `git pull` |
  | anything else | Start it again the way you installed it, with `cozyclay@latest` |

- After `npm install -g cozyclay`, **Update now** asks the registry for the newest release and installs it. **Restart now** starts the new version in the same terminal. If CozyClay cannot restart from the studio, the chip says so and names the command.
- On Windows the chip shows the command to copy instead. One-click update stays off there by design.
- `cclay update` installs the newest release globally from the terminal.
- Turn the check off for one launch with `--no-update-check` or `COZYCLAY_NO_UPDATE_CHECK=1`. Turn it off for good with `cclay update --off`, and back on with `cclay update --on`.

> **Asking an AI agent to set it up?** Give it this repository link. Its instructions are in
> [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md).

## What you can do

| | |
| --- | --- |
| **Stage** | Build the set from primitives and place point, spot and directional lights. Add rig characters, drawn as cube figures, or capsule stand-ins when nobody needs to move a limb. Fly the view like a 3D editor. |
| **Move** | Describe the action in the Agent panel. A second model, the motion writer, writes a motion spec, and a deterministic engine makes every frame and measures foot slide, contacts, balance and bodies inside props. The writer reads those numbers and contact sheets of the result before the take goes in. A motion can move props too. Runs and jumps follow captured human motion, sitting down, standing up and kneeling move the two legs apart, and a scene can hold a rope that is tied, draped, held and let go. It needs a model sign-in in the Agent panel. |
| **Shoot** | Put shots on a timeline, draw dolly rails in the Top-View, look through the lens. Turn a rail camera by hand and pick who it follows. Each shot knows the limits of the video model you target. A shot camera can look straight down or straight up, and each camera key can choose how its move is eased. |
| **Export** | Keyframe pack (first and last frame, greybox clip, camera, prompt), AI video reference zip (a mosaic-and-blur reference video and a prompt), mp4, depth and normal passes, contact sheet, OTIO cut list. |
| **Look** | The toon look (flat two-tone shading with black lines) is on by default in the viewport and in every capture and export. Turn it off under **Show** in the viewport toolbar. |
| **Undo anything** | Every edit, including each change the agent makes, is one undo step. |

## Direct it with AI

The same scene can be driven from three places, live, while you watch the viewport.

| Surface | Start | For |
| --- | --- | --- |
| **Agent panel** | `Cmd/Ctrl+B` in the studio | Chat with the agent inside the studio. Sign in with ChatGPT or use your own API key: Anthropic, OpenAI, Gemini, MiniMax, OpenRouter or CLIProxyAPI. |
| **MCP server** | `npx -y cozyclay mcp` | Claude Desktop, Claude Code, Cursor or any MCP client. |
| **Terminal** | `cclay live status --wait` | Coding agents that drive a running studio, JSON in and out. |

```json
{ "mcpServers": { "cozyclay": { "command": "npx", "args": ["-y", "cozyclay", "mcp"] } } }
```

## From source

```bash
git clone https://github.com/HaD0Yun/CozyClay.git && cd CozyClay
npm install
npm run dev     # http://127.0.0.1:5180/app/
npm test
```

Contribution rules are in [`AGENTS.md`](AGENTS.md). Open pull requests against `main`. First-time contributors sign the [CLA](CLA.md) by commenting on their pull request.

## Docs

| Read | For |
| --- | --- |
| [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md) | Install, run and connect, written for AI agents |
| [`docs/motion3-agent-guide.md`](docs/motion3-agent-guide.md) | The old motion engine (MCP, `cclay live`, `COZYCLAY_MOTION_ENGINE=old`): motion specs, compile and QA |
| [`docs/agent-cli.md`](docs/agent-cli.md) | `cclay live`, model providers, sessions |
| [`mcp/README.md`](mcp/README.md) | MCP tools and the live protocol |
| [`docs/studio-ui-ia.md`](docs/studio-ui-ia.md) | Every control and where it lives |
| [`docs/privacy.md`](docs/privacy.md) | Anonymous telemetry and how to turn it off (`cclay telemetry off`) |
| [`AGENTS.md`](AGENTS.md) | Contribution rules |

## Guides

| Read | For |
| --- | --- |
| [Greybox to AI video](https://cozyclay.org/greybox-to-video/) | Why a grey blockout is the most reliable input for a video model, and the block-then-generate loop |
| [Previs software compared](https://cozyclay.org/previs-software/) | Free, open source and browser-based previs tools side by side |
| [Seedance 2.5 camera control](https://cozyclay.org/seedance-camera-control/) | Getting the same camera on every take with a reference clip |
| [Camera control for AI video](https://cozyclay.org/ai-camera-control/) | Why camera prompts drift and what the models actually accept |

Found a bug or want a feature? [Open an issue](https://github.com/HaD0Yun/CozyClay/issues).

## License

AGPL-3.0-or-later. See [`LICENSE`](LICENSE), [`LICENSING.md`](LICENSING.md) and
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md). Made by [Doyun](https://github.com/HaD0Yun) at
[NomaDamas](https://github.com/NomaDamas).
