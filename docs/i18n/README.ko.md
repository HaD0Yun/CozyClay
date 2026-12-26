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
  <a href="https://cozyclay.org"><img src="../../docs/images/readme-hero.gif" alt="왼쪽: CozyClay 3.3에서 짠 밤의 추격 장면. 오른쪽: 그것으로 만든 Seedance 2.5 테이크." width="100%"></a>
  <br>
  <sub><b>왼쪽:</b> CozyClay 3.3 프리비즈. <b>오른쪽:</b> 그것으로 만든 Seedance 2.5 테이크.</sub>
</p>

<table>
  <tr>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-stones.gif" alt="징검다리: 위는 프리비즈, 아래는 Seedance 2.5 테이크" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-wheelbarrow.gif" alt="외바퀴 수레 경사로: 위는 프리비즈, 아래는 Seedance 2.5 테이크" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-subway.gif" alt="지하철 브레이크댄스: 위는 프리비즈, 아래는 Seedance 2.5 테이크" width="100%"></a></td>
  </tr>
  <tr>
    <td align="center"><sub>징검다리</sub></td>
    <td align="center"><sub>외바퀴 수레 경사로</sub></td>
    <td align="center"><sub>지하철 브레이크댄스</sub></td>
  </tr>
</table>

<p align="center"><sub>위: 프리비즈. 아래: 테이크. 전체 클립은 <a href="https://cozyclay.org">cozyclay.org</a>에 있습니다.</sub></p>

## 빠른 시작

Node.js 22.19 이상과 Chromium 브라우저가 필요합니다. 아래 명령으로 편집기를 엽니다.

```sh
npx cozyclay
```

코딩 에이전트가 장면을 만들게 하고 과정을 지켜보려면 플러그인을 추가합니다.

```sh
# Claude Code
claude plugin marketplace add HaD0Yun/CozyClay
claude plugin install cozyclay@cozyclay

# Codex
codex plugin marketplace add HaD0Yun/CozyClay
codex plugin add cozyclay@cozyclay
```

Three.js 파일 하나로 장면을 만들고 저장할 때마다 편집기에서 확인합니다. 카메라 레일과 컷을 다듬고 전체 구간을 영상이나 뎁스로 내보낼 수 있습니다.

Node.js 22.19 이상에서 저장소 루트에 다음 명령을 입력합니다.

```sh
npm ci
npm run dev
```

<http://127.0.0.1:5180/scene/>에서 장면을 확인합니다. `scene/content.js`에는 신뢰하는 코드만 넣으세요. 외부 에이전트를 연결하려면 다른 터미널에서 아래 명령을 실행한 뒤 출력된 설정을 클라이언트에 추가합니다.

```sh
node bin/scene/cli.mjs config --port 5180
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
| [독립 장면 편집기](../../scene/README.md) | `cclay scene serve`로 열고 `cclay mcp`로 외부 에이전트 연결 |
| [`INSTALL_FOR_AGENTS.md`](../../INSTALL_FOR_AGENTS.md) | AI 에이전트를 위해 쓴 설치·실행·연결 안내 |
| [`docs/agent-cli.md`](../agent-cli.md) | `cclay scene` |
| [`mcp/README.md`](../../mcp/README.md) | MCP 도구와 라이브 프로토콜 |
| [`scene/README.md`](../../scene/README.md) | `cclay-scene` |
| [`docs/privacy.md`](../privacy.md) | 익명 텔레메트리와 끄는 방법(`cclay telemetry off`) |

기여 규칙은 [`AGENTS.md`](../../AGENTS.md)에 있습니다. 풀 리퀘스트는 `main`으로 여세요. 처음 기여하는 분은 풀 리퀘스트에 댓글을 달아 [CLA](../../CLA.md)에 서명합니다.

## 에이전트 스킬

플러그인은 프로젝트 폴더에서 `npx cozyclay mcp`를 실행하며, 장면을 저장하기 전에는 포트를 열지 않습니다. [`plugins/cozyclay`](../../plugins/cozyclay) · [`.agents/plugins`](../../.agents/plugins/marketplace.json) · [`INSTALL_FOR_AGENTS.md`](../../INSTALL_FOR_AGENTS.md)

## License

AGPL-3.0-or-later. [`LICENSE`](../../LICENSE), [`LICENSING.md`](../../LICENSING.md),
[`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md)를 보세요. 만든 사람: [Doyun Ha](https://github.com/HaD0Yun).
