<p align="center">
  <img src="docs/images/cozyclay-banner-readme.jpg" alt="CozyClay" width="100%">
</p>

<p align="center">
  <a href="README.md">English</a> ·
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
  <a href="https://discord.gg/HFmXEPnv95">Discord</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
  <a href="https://discord.gg/HFmXEPnv95"><img alt="Discord" src="https://img.shields.io/badge/discord-join-5865F2?logo=discord&logoColor=white"></a>
</p>

<p align="center">
  <a href="https://cozyclay.org"><img src="docs/images/readme-hero.gif" alt="Links: eine nächtliche Verfolgungsjagd, geblockt in CozyClay 3.3. Rechts: der daraus erzeugte Seedance-2.5-Take." width="100%"></a>
  <br>
  <sub><b>Links:</b> Previs in CozyClay 3.3. <b>Rechts:</b> der daraus erzeugte Seedance-2.5-Take.</sub>
</p>

<table>
  <tr>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-stones.gif" alt="Trittsteine: oben die Previs, unten der Seedance-2.5-Take" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-wheelbarrow.gif" alt="Schubkarrenrampe: oben die Previs, unten der Seedance-2.5-Take" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-subway.gif" alt="Breakdance in der U-Bahn: oben die Previs, unten der Seedance-2.5-Take" width="100%"></a></td>
  </tr>
  <tr>
    <td align="center"><sub>Trittsteine</sub></td>
    <td align="center"><sub>Schubkarrenrampe</sub></td>
    <td align="center"><sub>Breakdance in der U-Bahn</sub></td>
  </tr>
</table>

<p align="center"><sub>Oben: Previs. Unten: der Take. Die vollständigen Clips gibt es auf <a href="https://cozyclay.org">cozyclay.org</a>.</sub></p>

## Warum: Ein Text-Prompt fasst keine ganze Szene

KI-Video kostet pro Take Geld, und jeder Fehlschuss heißt: noch einmal bezahlen.

Triff diese Entscheidungen vorher in 3D, wo Änderungen billig sind. Das Videomodell bekommt die
Einstellung dann als Referenzvideo und einen aus der Szene gelesenen Prompt. Es folgt deinem Blocking, statt zu raten.

| Was ein Prompt nicht sagen kann | Wo du es festlegst |
| --- | --- |
| Wo alle stehen | **Stage** |
| Wie sie sich bewegen | **Move** |
| Wo die Kamera steht | **Shoot** |
| Wann geschnitten wird | **Shoot** |

## So funktioniert es: Stage, Move, Shoot, Export

Eine Szene von Anfang bis Ende, in der Reihenfolge, in der eine Filmcrew arbeitet: den Ort bauen, die
Handlung durchspielen, die Kamera darauf richten und das Ganze dann an das Videomodell übergeben.

<table>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-stage.gif" alt="Stage: ein vom Agenten gebauter Marktplatz" width="100%"><br>
      <b>1. Stage</b><br>
      Bau den Ort und die Besetzung. Sag dem Agenten, was dort steht, oder setz die Blöcke selbst: Gebäude, Requisiten, Lichter und Würfelfiguren als Darsteller.
    </td>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-move.gif" alt="Move: der Kurier übergibt dem Bäcker das Paket" width="100%"><br>
      <b>2. Move</b><br>
      Sag in einem Satz, was passiert. Der Agent macht daraus Bewegung, prüft, dass die Füße am Boden bleiben und die Hände an dem, was sie halten, und legt sie auf die Timeline. Requisiten bewegen sich mit den Darstellern.
    </td>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-shoot.gif" alt="Shoot: drei Einstellungen auf einer Timeline" width="100%"><br>
      <b>3. Shoot</b><br>
      Entscheide, was das Publikum sieht. Füg Einstellungen auf der Timeline hinzu, leg eine Schiene für die Kamera oder lass sie einem Darsteller folgen, und schau durch das Objektiv, um jede Einstellung zu kadrieren.
    </td>
  </tr>
</table>

**4. Export.** Übergib die Einstellung an das Videomodell. **File › Export** liefert drei Dateien. Halte Alt
(⌥ Option auf dem Mac) gedrückt für das Keyframe-Paket, Tiefen- und Normalen-Standbilder, ein Storyboard-Blatt und eine OTIO-Schnittliste.

| Export | Was du bekommst |
| --- | --- |
| **AI video reference** | Ein Referenzvideo mit Mosaik und Unschärfe sowie einen Prompt mit der Handlung jeder Einstellung, in einem Zip |
| **Depth** | Die ganze Timeline als Tiefenvideo, inklusive Rauch und Glas |
| **Video** | Die ganze Timeline als mp4 |

## Neu in 3.3: deine Kamera und deine Schnitte, die eigene Bewegung eines Menschen

Ein Videomodell kopiert alles, was die Referenz zeigt, auch steife Posen der Würfelfiguren. Der Export
AI video reference verbirgt die Figur und behält Kamera, Schnitte und Blocking, sodass das Modell die
Szene mit seiner eigenen natürlichen Bewegung spielt.

<p align="center">
  <img src="docs/images/readme/ref-3way.gif" alt="Previs, AI video reference und Seedance-2.5-Take derselben Einstellung" width="100%">
  <br>
  <sub><b>Previs</b> in CozyClay inszeniert, bewegt und gedreht · <b>AI video reference</b> jedes vierte Bild ein leichtes Mosaik, dazwischen eine bewegte Unschärfe · <b>Seedance-2.5-Take</b> gleiche Kamera, gleiche Schnitte, ein Mensch statt einer Gliederpuppe</sub>
</p>

- **AI video reference (Zip).** Das Referenzvideo, eine `prompt.txt` mit Kamerabewegung und Schnitten jeder Einstellung und die Szene als Daten. Der Agent, der die Szene gebaut hat, schreibt, was in jeder Einstellung passiert und wann.
- **Von einem Modell geschrieben, von einer Engine gebaut.** Beschreib die Handlung. Ein Bewegungsautor plant sie, eine deterministische Engine erzeugt jedes Bild und prüft Fußrutschen, Kontakte und Balance. Läufe folgen aufgezeichneten Läufern, Sprünge folgen der Schwerkraft.
- **Würfelfiguren im Toon-Look.** Figuren sind Würfelfiguren, flach mit schwarzen Linien gezeichnet. Das Studio öffnet sich auf der Bühne mit dem Agenten daneben, und du bringst dein eigenes ChatGPT, Claude oder deinen eigenen API-Schlüssel mit.
- **Alles rückgängig machen.** Jede Bearbeitung, auch jede Änderung durch den Agenten, ist ein Rückgängig-Schritt.

Alles in 3.3 steht im [Changelog](CHANGELOG.md).

## Mit KI inszenieren: Dein Agent baut die Szene, während du zusiehst

Dieselbe Szene lässt sich von drei Stellen aus steuern, live im Viewport. Bring ChatGPT, Anthropic,
OpenAI, Gemini, MiniMax, OpenRouter oder CLIProxyAPI mit.

| Oberfläche | Start | Für |
| --- | --- | --- |
| **Agent panel** | `Cmd/Ctrl+B` im Studio | Chat neben dem Viewport, jede Änderung siehst du ankommen. Melde dich mit ChatGPT an oder nutze deinen eigenen Schlüssel; die Körperbewegung läuft über dieselbe Anmeldung. |
| **MCP server** | `npx -y cozyclay mcp` | Claude Desktop, Claude Code, Cursor oder jeder MCP-Client. Der Agent bearbeitet die Szene in dem Studio, das du geöffnet hast. |
| **Terminal** | `cclay live status --wait` | Coding-Agenten, die ein laufendes Studio aus der Shell steuern, JSON rein und raus. |

```json
{ "mcpServers": { "cozyclay": { "command": "npx", "args": ["-y", "cozyclay", "mcp"] } } }
```

## Schnellstart

```bash
npx cozyclay
```

Das ist die ganze Installation. Du brauchst Node.js 22.19 oder neuer und einen Chromium-Browser. Du brauchst
keine GPU, kein Python und keinen Modell-Download. Das Studio öffnet sich unter `http://127.0.0.1:5180/app/`.

**Noch nie ein Terminal benutzt?** Lade stattdessen die App herunter. Beim ersten Start wird CozyClay heruntergeladen, das kann ein paar Minuten dauern.

- [CozyClay für macOS](https://github.com/HaD0Yun/cozyclay-releases/releases/latest/download/CozyClay.dmg) (Apple Silicon und Intel, macOS 12 oder neuer)
- [CozyClay für Windows](https://github.com/HaD0Yun/CozyClay/releases/download/windows-installer/CozyClay-Setup.exe) (wenn Windows „Der Computer wurde durch Windows geschützt“ anzeigt, wähle „Weitere Informationen“ und dann „Trotzdem ausführen“)

> **Soll ein KI-Agent es einrichten?** Gib ihm den Link zu diesem Repository. Seine Anleitung steht in
> [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md).

<details>
<summary><b>Aktualisieren</b></summary>

- Wenn ein Release erscheint, gibt das Terminal eine Zeile aus und das Studio zeigt in der oberen Leiste einen **Update**-Chip (ein Source-Klon bekommt nur die Zeile). Beide nennen den Schritt, der dazu passt, wie du CozyClay installiert und gestartet hast:

  | Installiert mit | Schritt |
  |---|---|
  | `npx cozyclay` | Beenden und `npx cozyclay@latest` ausführen |
  | `npm install -g cozyclay` | **Update now** im Chip, oder `npm install -g cozyclay@latest` |
  | `npm install cozyclay` in einem Projekt | `npm update cozyclay` in diesem Projekt |
  | dem Installer oder der Desktop-App | CozyClay schließen und wieder öffnen |
  | dem Store-Paket | Im Store aktualisieren |
  | einem Source-Klon | `git pull` |
  | anderem | So neu starten, wie du installiert hast, mit `cozyclay@latest` |

- Nach `npm install -g cozyclay` fragt **Update now** die Registry nach dem neuesten Release und installiert es. **Restart now** startet die neue Version im selben Terminal. Kann CozyClay nicht aus dem Studio neu starten, sagt der Chip das und nennt den Befehl.
- Unter Windows zeigt der Chip stattdessen den Befehl zum Kopieren. Ein-Klick-Updates sind dort bewusst abgeschaltet.
- `cclay update` installiert das neueste Release global aus dem Terminal.
- Schalte die Prüfung für einen Start mit `--no-update-check` oder `COZYCLAY_NO_UPDATE_CHECK=1` ab. Dauerhaft abschalten mit `cclay update --off`, wieder einschalten mit `cclay update --on`.

</details>

<details>
<summary><b>Aus dem Quellcode</b></summary>

```bash
git clone https://github.com/HaD0Yun/CozyClay.git && cd CozyClay
npm install
npm run dev     # http://127.0.0.1:5180/app/
npm test
```

Die Beitragsregeln stehen in [`AGENTS.md`](AGENTS.md). Öffne Pull Requests gegen `main`. Wer zum ersten Mal beiträgt, unterschreibt die [CLA](CLA.md) per Kommentar im eigenen Pull Request.

</details>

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
| [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md) | Installieren, starten und verbinden, geschrieben für KI-Agenten |
| [`docs/agent-cli.md`](docs/agent-cli.md) | `cclay live`, Modellanbieter, Sitzungen |
| [`mcp/README.md`](mcp/README.md) | MCP-Werkzeuge und das Live-Protokoll |
| [`docs/studio-ui-ia.md`](docs/studio-ui-ia.md) | Jedes Bedienelement und wo es sitzt |
| [`docs/motion3-agent-guide.md`](docs/motion3-agent-guide.md) | Die alte Bewegungs-Engine (MCP, `cclay live`, `COZYCLAY_MOTION_ENGINE=old`): Bewegungsspezifikationen, Kompilierung und QA |
| [`docs/privacy.md`](docs/privacy.md) | Anonyme Telemetrie und wie man sie abschaltet (`cclay telemetry off`) |
| [`AGENTS.md`](AGENTS.md) | Beitragsregeln |

## Agenten-Skills

Dieses Repo liefert unter [`.agents/plugins/`](.agents/plugins/marketplace.json) einen agentenunabhängigen Plugin-Marktplatz mit: Skills für Previs im Browser (Blocking, Posen, Kameras, Schnitte) und zum Steuern des CozyClay-MCP aus einem Coding-Agenten, dazu eine mitgelieferte `.mcp.json`, die `npx -y cozyclay mcp` ausführt.

In Agenten, die `.agents/plugins` unterstützen, füg dieses Repository als Marktplatz hinzu und installier daraus das Plugin `cozyclay`. Dasselbe Plugin liegt in [`plugins/cozyclay`](plugins/cozyclay) für Hosts, die Claude-Code- oder Codex-Manifeste lesen (zum Beispiel `/plugin install cozyclay --marketplace HaD0Yun/CozyClay`). Ausführliche Installations- und Startnotizen für jeden Agenten stehen weiterhin in [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md).

## Block deine erste Einstellung

Frei, quelloffen und in unter einer Minute in deinem Browser: `npx cozyclay`.
Fragen und Takes gehören in den [Discord](https://discord.gg/HFmXEPnv95). Einen Fehler gefunden oder einen Funktionswunsch?
[Eröffne ein Issue](https://github.com/HaD0Yun/CozyClay/issues).

## Lizenz

AGPL-3.0-or-later. Siehe [`LICENSE`](LICENSE), [`LICENSING.md`](LICENSING.md) und
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md). Gemacht von [Doyun](https://github.com/HaD0Yun) bei
[NomaDamas](https://github.com/NomaDamas).
