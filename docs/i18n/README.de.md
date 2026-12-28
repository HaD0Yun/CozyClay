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
  <img src="../../docs/images/readme/editor-4.gif" alt="Der Editor von CozyClay 4.0: Ein Lkw folgt einem gezeichneten Pfad, während die Kamera auf ihrer Schiene fährt" width="100%">
  <br>
  <sub>Der Editor von 4.0. Ein Lkw und die Kamera fahren jeweils auf ihrem eigenen Pfad, unten steht das Bild der Aufnahmekamera.</sub>
</p>

<p align="center">
  <img src="../../docs/images/readme/scenes-4.gif" alt="Acht bewegte Szenen: ein Schachzug, eine Galaxie, eine Dampflok, Quallen, ein Bonsai, ein Gewächshaus im All, ein Auge hinter einem Bullauge, gefaltete Pullover" width="100%">
  <br>
  <sub>Szenen, die ein Coding-Agent in CozyClay 4.0 geschrieben hat. Jede ist eine einzige Three.js-Datei.</sub>
</p>

## So funktioniert es

1. **Beschreib deinem Agenten die Szene.** Claude Code, Codex oder ein anderer MCP-Client schreibt sie als eine Three.js-Datei. Jedes Speichern erscheint im offenen Editor.
2. **Mach von Hand weiter.** Verschiebe Dinge, stelle Posen ein, zeichne den Kamerapfad und setz die Schnitte. Deine Änderungen liegen neben der Datei und bleiben, wenn der Agent sie neu schreibt.
3. **Exportiere die Referenz.** Die ganze Timeline als Video, Tiefe oder Unschärfe und Mosaik (mp4). Gib sie einem Videomodell wie Seedance.

<p align="center">
  <a href="https://cozyclay.org"><img src="../../docs/images/readme-hero.gif" alt="Links: eine nächtliche Verfolgungsjagd, geblockt in CozyClay 3.3. Rechts: der daraus erzeugte Seedance-2.5-Take." width="100%"></a>
  <br>
  <sub><b>Links:</b> Previs in CozyClay 3.3. <b>Rechts:</b> der daraus erzeugte Seedance-2.5-Take.</sub>
</p>

## Schnellstart

<!-- 4.0 release: remove this note and put npm first (docs/releasing.md) -->
> **4.0 ist noch nicht auf npm.** Diese Seite beschreibt 4.0. Bis zur Veröffentlichung installiert `npx cozyclay` die 3.3.10, und die Plugins unten starten nicht. Wer 4.0 heute nutzen will, startet es aus dem Quellcode.

Du brauchst Node.js 22.19 oder neuer und einen Chromium-Browser.

### Aus dem Quellcode

```sh
git clone https://github.com/HaD0Yun/CozyClay.git
cd CozyClay
npm ci
npm run build:scene
node bin/cozyclay.mjs
```

Das öffnet die Beispielszene. Für eine eigene Szene wechselst du in deinen Projektordner und verbindest deinen Agenten.

```sh
# Claude Code
claude mcp add cozyclay -- node /path/to/CozyClay/bin/cozyclay.mjs mcp

# Codex
codex mcp add cozyclay -- node /path/to/CozyClay/bin/cozyclay.mjs mcp
```

Dann bitte um eine Szene:

```text
Mach eine Szene mit drei Einstellungen von einem Leuchtturm im Sturm und gib mir den Link zum Editor.
```

Szenencode läuft in deinem Browser. Öffne nur Dateien, denen du vertraust.

### Über npm, sobald 4.0 erschienen ist

```sh
npx cozyclay
```

Öffnet `scene/content.js` im aktuellen Ordner oder das Beispiel. Mit dem Plugin baut dein Agent die Szene, während du zusiehst.

```sh
# Claude Code
claude plugin marketplace add HaD0Yun/CozyClay
claude plugin install cozyclay@cozyclay

# Codex
codex plugin marketplace add HaD0Yun/CozyClay
codex plugin add cozyclay@cozyclay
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

## Lizenz

AGPL-3.0-or-later. Siehe [`LICENSE`](../../LICENSE), [`LICENSING.md`](../../LICENSING.md) und
[`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md). Gemacht von [Doyun Ha](https://github.com/HaD0Yun).
