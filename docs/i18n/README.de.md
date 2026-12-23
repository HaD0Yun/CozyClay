<p align="center">
  <img src="../../docs/images/cozyclay-banner-readme.jpg" alt="CozyClay" width="100%">
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.ko.md">한국어</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <b>Deutsch</b> ·
  <a href="README.pt-BR.md">Português (BR)</a> ·
  <a href="README.ru.md">Русский</a>
</p>

<h1 align="center">Erst die Einstellung in 3D blocken, dann generieren</h1>

<p align="center">
  Freie Open-Source-Previs. Beschreib dem Agenten die Szene, setz Kamera und Schnitte,<br>
  dann exportier eine Referenz, der das KI-Videomodell folgt.
</p>

<p align="center">
  <a href="#schnellstart"><b>CozyClay installieren</b></a> ·
  <a href="https://cozyclay.org">cozyclay.org</a> ·
  <a href="https://discord.gg/CDKmnABgMk">Discord</a> ·
  <a href="../../CHANGELOG.md">Changelog</a>
</p>

> **Dieses Repository ist das Open-Source-3D-Studio** (Blocking, Posen, Kamera und Schnitte im Browser).
> **CozyClay Desktop** (die Mac-App mit Canvas, Agent und KI-Video-Konten) ist ein eigenes Produkt und wird hier nicht entwickelt.
> Fragen, Fehler und Early Access zu Desktop: **[komm in den Discord](https://discord.gg/CDKmnABgMk)**.

<p align="center">
  <a href="../../LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
</p>

<p align="center">
  <a href="https://cozyclay.org"><img src="../../docs/images/readme-hero.gif" alt="Links: eine nächtliche Verfolgungsjagd, geblockt in CozyClay 3.3. Rechts: der daraus erzeugte Seedance-2.5-Take." width="100%"></a>
  <br>
  <sub><b>Links:</b> Previs in CozyClay 3.3. <b>Rechts:</b> der daraus erzeugte Seedance-2.5-Take.</sub>
</p>

<table>
  <tr>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-stones.gif" alt="Trittsteine: oben die Previs, unten der Seedance-2.5-Take" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-wheelbarrow.gif" alt="Schubkarrenrampe: oben die Previs, unten der Seedance-2.5-Take" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-subway.gif" alt="Breakdance in der U-Bahn: oben die Previs, unten der Seedance-2.5-Take" width="100%"></a></td>
  </tr>
  <tr>
    <td align="center"><sub>Trittsteine</sub></td>
    <td align="center"><sub>Schubkarrenrampe</sub></td>
    <td align="center"><sub>Breakdance in der U-Bahn</sub></td>
  </tr>
</table>

<p align="center"><sub>Oben: Previs. Unten: der Take. Die vollständigen Clips gibt es auf <a href="https://cozyclay.org">cozyclay.org</a>.</sub></p>

## Schnellstart

Benötigt Node.js 22.19 oder neuer und einen Chromium-Browser. Dieser Befehl öffnet den Editor.

```sh
npx cozyclay
```

Damit ein Coding-Agent die Szene baut, während du zusiehst, füge das Plugin hinzu.

```sh
# Claude Code
claude plugin marketplace add HaD0Yun/CozyClay
claude plugin install cozyclay@cozyclay

# Codex
codex plugin marketplace add HaD0Yun/CozyClay
codex plugin add cozyclay@cozyclay
```

Erstelle eine Szene in einer einzigen Three.js-Datei und prüfe nach jedem Speichern die Vorschau. Passe Kamerafahrten und Schnitte an und exportiere die ganze Sequenz als Video oder Tiefenvideo.

Führe diese Befehle mit Node.js 22.19 oder neuer im Stammverzeichnis des Repositorys aus.

```sh
npm ci
npm run dev
```

Öffne <http://127.0.0.1:5180/scene/>. Verwende in `scene/content.js` nur vertrauenswürdigen Code. Um einen externen Agenten zu verbinden, führe diesen Befehl in einem zweiten Terminal aus und übernimm die ausgegebene Konfiguration in deinen Client.

```sh
node bin/scene/cli.mjs config --port 5180
```

Die veröffentlichten Apps können von diesem Branch abweichen. [macOS](https://github.com/HaD0Yun/cozyclay-releases/releases/latest/download/CozyClay.dmg) · [Windows](https://github.com/HaD0Yun/CozyClay/releases/download/windows-installer/CozyClay-Setup.exe) · [npm](https://www.npmjs.com/package/cozyclay)

## Anleitungen

| Lesen | Für |
| --- | --- |
| [Greybox to AI video](https://cozyclay.org/greybox-to-video/) | Warum ein graues Blockout die verlässlichste Eingabe für ein Videomodell ist, und der Ablauf erst blocken, dann generieren |
| [Seedance 2.5 camera control](https://cozyclay.org/seedance-camera-control/) | Mit einem Referenzclip bei jedem Take dieselbe Kamera bekommen |
| [Previs software compared](https://cozyclay.org/previs-software/) | Freie, quelloffene und browserbasierte Previs-Werkzeuge im Vergleich |
| [Camera control for AI video](https://cozyclay.org/ai-camera-control/) | Warum Kamera-Prompts abdriften und was die Modelle tatsächlich annehmen |

## Doku

| Lesen | Für |
| --- | --- |
| [`INSTALL_FOR_AGENTS.md`](../../INSTALL_FOR_AGENTS.md) | Installieren, starten und verbinden, geschrieben für KI-Agenten |
| [`docs/agent-cli.md`](../agent-cli.md) | `cclay scene` |
| [`mcp/README.md`](../../mcp/README.md) | MCP-Werkzeuge und das Live-Protokoll |
| [`scene/README.md`](../../scene/README.md) | `cclay-scene` |
| [`docs/privacy.md`](../privacy.md) | Anonyme Telemetrie und wie man sie abschaltet (`cclay telemetry off`) |

Die Beitragsregeln stehen in [`AGENTS.md`](../../AGENTS.md). Öffne Pull Requests gegen `main`. Wer zum ersten Mal beiträgt, unterschreibt die [CLA](../../CLA.md) per Kommentar im eigenen Pull Request.

## Agenten-Skills

Das Plugin startet `npx cozyclay mcp` im Projektverzeichnis und öffnet keinen Port, bevor eine Szene gespeichert ist. [`plugins/cozyclay`](../../plugins/cozyclay) · [`.agents/plugins`](../../.agents/plugins/marketplace.json) · [`INSTALL_FOR_AGENTS.md`](../../INSTALL_FOR_AGENTS.md)

## Lizenz

AGPL-3.0-or-later. Siehe [`LICENSE`](../../LICENSE), [`LICENSING.md`](../../LICENSING.md) und
[`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md). Gemacht von [Doyun Ha](https://github.com/HaD0Yun).
