<p align="center">
  <img src="../../docs/images/cozyclay-banner-readme.jpg" alt="CozyClay" width="100%">
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <b>한국어</b> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.pt-BR.md">Português (BR)</a> ·
  <a href="README.ru.md">Русский</a>
</p>

<h1 align="center">샷을 3D로 먼저 짜고, 그다음에 생성하세요</h1>

<p align="center">
  무료 오픈소스 프리비즈. 에이전트에게 장면을 말하고, 카메라와 컷을 정한 뒤,<br>
  AI 영상 모델이 따라갈 레퍼런스로 내보냅니다.
</p>

<p align="center">
  <a href="#빠른-시작"><b>CozyClay 설치</b></a> ·
  <a href="https://cozyclay.org">cozyclay.org</a> ·
  <a href="https://discord.gg/CDKmnABgMk">Discord</a> ·
  <a href="../../CHANGELOG.md">변경 내역</a>
</p>

> **이 저장소는 오픈소스 3D Studio입니다** (브라우저에서 블로킹, 포즈, 카메라, 컷).
> **CozyClay Desktop** (캔버스, 에이전트, AI 영상 계정을 쓰는 Mac 앱)은 별도 제품이며 이 저장소에서 개발하지 않습니다.
> Desktop 질문, 버그, Early Access: **[Discord로 와 주세요](https://discord.gg/CDKmnABgMk)**.

<p align="center">
  <a href="../../LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
</p>

<p align="center">
  <img src="../../docs/images/readme/editor-4.gif" alt="CozyClay 4.0 편집기: 트럭이 그려 둔 경로를 달리고 카메라가 레일을 따라간다" width="100%">
  <br>
  <sub>4.0 편집기. 트럭과 카메라가 각자 그린 경로를 따라 움직이고, 아래에 촬영 카메라 화면이 보입니다.</sub>
</p>

<p align="center">
  <img src="../../docs/images/readme/scenes-4.gif" alt="움직이는 장면 여덟 개: 체스 한 수, 은하, 증기 기관차, 해파리, 분재, 우주 온실, 둥근 창 너머의 눈, 개어 둔 스웨터" width="100%">
  <br>
  <sub>코딩 에이전트가 CozyClay 4.0에서 만든 장면들. 장면마다 Three.js 파일 하나입니다.</sub>
</p>

## 이렇게 씁니다

1. **에이전트에게 장면을 말합니다.** Claude Code, Codex 등 MCP를 쓰는 에이전트가 장면을 Three.js 파일 하나로 만듭니다. 저장할 때마다 열린 편집기에 나타납니다.
2. **직접 손봅니다.** 물체를 옮기고, 포즈를 잡고, 카메라 경로를 그리고, 컷을 나눕니다. 직접 고친 내용은 파일 옆에 따로 저장되어 에이전트가 코드를 다시 써도 남습니다.
3. **레퍼런스로 내보냅니다.** 전체 구간을 영상, 뎁스, 블러·모자이크(mp4)로 저장해 Seedance 같은 영상 모델에 넣습니다.

<p align="center">
  <a href="https://cozyclay.org"><img src="../../docs/images/readme-hero.gif" alt="왼쪽: CozyClay 3.3에서 짠 밤의 추격 장면. 오른쪽: 그것으로 만든 Seedance 2.5 테이크." width="100%"></a>
  <br>
  <sub><b>왼쪽:</b> CozyClay 3.3 프리비즈. <b>오른쪽:</b> 그것으로 만든 Seedance 2.5 테이크.</sub>
</p>

## 빠른 시작

<!-- 4.0 release: remove this note and put npm first (docs/releasing.md) -->
> **4.0은 아직 npm에 없습니다.** 이 문서는 4.0 기준입니다. 출시 전까지 `npx cozyclay`는 3.3.10을 설치하고, 아래 플러그인은 실행되지 않습니다. 지금 4.0을 쓰려면 소스에서 실행하세요.

Node.js 22.19 이상과 Chromium 브라우저가 필요합니다.

### 소스에서 실행

```sh
git clone https://github.com/HaD0Yun/CozyClay.git
cd CozyClay
npm ci
npm run build:scene
node bin/cozyclay.mjs
```

예제 장면이 열립니다. 내 장면을 만들려면 작업할 프로젝트 폴더에서 에이전트를 연결합니다.

```sh
# Claude Code
claude mcp add cozyclay -- node /path/to/CozyClay/bin/cozyclay.mjs mcp

# Codex
codex mcp add cozyclay -- node /path/to/CozyClay/bin/cozyclay.mjs mcp
```

그다음 장면을 부탁합니다.

```text
폭풍 속 등대를 세 컷짜리 장면으로 만들고 편집기 링크를 줘.
```

장면 코드는 브라우저에서 실행됩니다. 믿을 수 있는 파일만 여세요.

### npm으로 설치 (4.0 출시 후)

```sh
npx cozyclay
```

현재 폴더의 `scene/content.js`를 열고, 없으면 예제를 엽니다. 플러그인을 추가하면 에이전트가 장면을 만드는 과정을 지켜볼 수 있습니다.

```sh
# Claude Code
claude plugin marketplace add HaD0Yun/CozyClay
claude plugin install cozyclay@cozyclay

# Codex
codex plugin marketplace add HaD0Yun/CozyClay
codex plugin add cozyclay@cozyclay
```

배포한 앱은 이 브랜치와 기능이 다를 수 있습니다. [macOS](https://github.com/HaD0Yun/cozyclay-releases/releases/latest/download/CozyClay.dmg) · [Windows](https://github.com/HaD0Yun/CozyClay/releases/download/windows-installer/CozyClay-Setup.exe) · [npm](https://www.npmjs.com/package/cozyclay)

## 가이드

| 문서 | 내용 |
| --- | --- |
| [Greybox to AI video](https://cozyclay.org/greybox-to-video/) | 회색 블록아웃이 왜 영상 모델에 가장 믿을 만한 입력인지, 그리고 블로킹 후 생성하는 흐름 |
| [Seedance 2.5 camera control](https://cozyclay.org/seedance-camera-control/) | 레퍼런스 클립으로 매 테이크 같은 카메라 얻기 |
| [Previs software compared](https://cozyclay.org/previs-software/) | 무료·오픈소스·브라우저 기반 프리비즈 도구 비교 |
| [Camera control for AI video](https://cozyclay.org/ai-camera-control/) | 카메라 프롬프트가 흔들리는 이유와 모델이 실제로 받아들이는 것 |

## 문서

| 문서 | 내용 |
| --- | --- |
| [`INSTALL_FOR_AGENTS.md`](../../INSTALL_FOR_AGENTS.md) | AI 에이전트를 위해 쓴 설치·실행·연결 안내 |
| [`docs/agent-cli.md`](../agent-cli.md) | `cclay scene` |
| [`mcp/README.md`](../../mcp/README.md) | MCP 도구와 라이브 프로토콜 |
| [`scene/README.md`](../../scene/README.md) | `cclay-scene` |
| [`docs/privacy.md`](../privacy.md) | 익명 텔레메트리와 끄는 방법(`cclay telemetry off`) |

기여 규칙은 [`AGENTS.md`](../../AGENTS.md)에 있습니다. 풀 리퀘스트는 `main`으로 여세요. 처음 기여하는 분은 풀 리퀘스트에 댓글을 달아 [CLA](../../CLA.md)에 서명합니다.

## License

AGPL-3.0-or-later. [`LICENSE`](../../LICENSE), [`LICENSING.md`](../../LICENSING.md),
[`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md)를 보세요. 만든 사람: [Doyun Ha](https://github.com/HaD0Yun).
