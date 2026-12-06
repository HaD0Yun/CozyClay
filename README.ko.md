<p align="center">
  <img src="docs/images/cozyclay-banner-readme.jpg" alt="CozyClay" width="100%">
</p>

<p align="center">
  <a href="README.md">English</a> ·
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
  <a href="https://discord.gg/HFmXEPnv95">Discord</a> ·
  <a href="CHANGELOG.md">변경 내역</a>
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
  <a href="https://discord.gg/HFmXEPnv95"><img alt="Discord" src="https://img.shields.io/badge/discord-join-5865F2?logo=discord&logoColor=white"></a>
</p>

<p align="center">
  <a href="https://cozyclay.org"><img src="docs/images/readme-hero.gif" alt="왼쪽: CozyClay 3.3에서 짠 밤의 추격 장면. 오른쪽: 그것으로 만든 Seedance 2.5 테이크." width="100%"></a>
  <br>
  <sub><b>왼쪽:</b> CozyClay 3.3 프리비즈. <b>오른쪽:</b> 그것으로 만든 Seedance 2.5 테이크.</sub>
</p>

<table>
  <tr>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-stones.gif" alt="징검다리: 위는 프리비즈, 아래는 Seedance 2.5 테이크" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-wheelbarrow.gif" alt="외바퀴 수레 경사로: 위는 프리비즈, 아래는 Seedance 2.5 테이크" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-subway.gif" alt="지하철 브레이크댄스: 위는 프리비즈, 아래는 Seedance 2.5 테이크" width="100%"></a></td>
  </tr>
  <tr>
    <td align="center"><sub>징검다리</sub></td>
    <td align="center"><sub>외바퀴 수레 경사로</sub></td>
    <td align="center"><sub>지하철 브레이크댄스</sub></td>
  </tr>
</table>

<p align="center"><sub>위: 프리비즈. 아래: 테이크. 전체 클립은 <a href="https://cozyclay.org">cozyclay.org</a>에 있습니다.</sub></p>

## 왜: 텍스트 프롬프트 하나로는 장면 전체를 담을 수 없습니다

AI 영상은 테이크마다 돈이 들고, 한 번 빗나가면 다시 내야 합니다.

그러니 이 결정들은 고치는 값이 싼 3D에서 먼저 내립니다. 그러면 영상 모델은 샷을 레퍼런스 영상과,
장면에서 읽어 낸 프롬프트로 받습니다. 추측하지 않고 내 블로킹을 따라갑니다.

| 프롬프트로는 말할 수 없는 것 | 정하는 곳 |
| --- | --- |
| 누가 어디에 서는지 | **Stage** |
| 어떻게 움직이는지 | **Move** |
| 카메라가 어디 있는지 | **Shoot** |
| 언제 컷이 바뀌는지 | **Shoot** |

## 작동 방식: stage, move, shoot, export

장면 하나를 처음부터 끝까지, 촬영 현장이 일하는 순서대로 만듭니다. 공간을 짓고, 연기를 시키고,
카메라를 대고, 영상 모델에 넘깁니다.

<table>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-stage.gif" alt="Stage: 에이전트가 지은 마을 광장" width="100%"><br>
      <b>1. Stage</b><br>
      공간과 출연진을 만듭니다. 무엇이 있는지 에이전트에게 말하거나 블록을 직접 놓습니다. 건물, 소품, 조명, 큐브 인형 배우.
    </td>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-move.gif" alt="Move: 배달원이 제빵사에게 소포를 건넨다" width="100%"><br>
      <b>2. Move</b><br>
      무슨 일이 일어나는지 한 문장으로 말합니다. 에이전트가 그걸 모션으로 바꾸고, 발이 땅에 붙어 있는지, 손이 쥔 물건에서 떨어지지 않는지 확인한 뒤 타임라인에 올립니다. 소품은 배우와 함께 움직입니다.
    </td>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-shoot.gif" alt="Shoot: 타임라인 하나에 샷 세 개" width="100%"><br>
      <b>3. Shoot</b><br>
      관객이 무엇을 볼지 정합니다. 타임라인에 샷을 더하고, 카메라가 탈 레일을 깔거나 배우를 따라가게 하고, 렌즈로 들여다보며 샷마다 구도를 잡습니다.
    </td>
  </tr>
</table>

**4. Export.** 샷을 영상 모델에 넘깁니다. **File › Export**에서 파일 세 가지를 받습니다. Alt
(Mac은 ⌥ Option)를 누르고 있으면 키프레임 팩, 깊이·노말 스틸, 스토리보드 시트, OTIO 컷 리스트도 나옵니다.

| Export | 받는 것 |
| --- | --- |
| **AI video reference** | 모자이크와 블러를 입힌 레퍼런스 영상과 샷마다 액션을 적은 프롬프트, zip 하나로 |
| **Depth** | 타임라인 전체를 깊이 영상으로. 연기와 유리도 포함 |
| **Video** | 타임라인 전체를 mp4로 |

## 3.3의 새 기능: 카메라와 컷은 내 것, 움직임은 사람의 것

영상 모델은 레퍼런스에 보이는 걸 그대로 따라 합니다. 뻣뻣한 큐브 인형 포즈까지요. AI video
reference 내보내기는 인형을 가리고 카메라, 컷, 블로킹만 남깁니다. 그래서 모델은 장면을 자기만의
자연스러운 움직임으로 연기합니다.

<p align="center">
  <img src="docs/images/readme/ref-3way.gif" alt="같은 샷의 프리비즈, AI 영상 레퍼런스, Seedance 2.5 테이크" width="100%">
  <br>
  <sub><b>프리비즈</b> CozyClay에서 stage, move, shoot · <b>AI 영상 레퍼런스</b> 네 프레임에 한 번 옅은 모자이크, 그 사이는 움직이는 블러 · <b>Seedance 2.5 테이크</b> 같은 카메라, 같은 컷, 마네킹 대신 사람</sub>
</p>

- **AI video reference (zip).** 레퍼런스 영상, 샷마다 카메라 움직임과 컷을 적은 `prompt.txt`, 그리고 데이터로 된 장면. 장면을 지은 에이전트가 샷마다 무슨 일이 언제 일어나는지 씁니다.
- **모델이 쓰고, 엔진이 만듭니다.** 액션을 설명하면 모션 작성자가 계획을 세우고, 결정적 엔진이 모든 프레임을 만들면서 발 미끄러짐, 접촉, 균형을 확인합니다. 달리기는 실제로 캡처한 주자를 따르고, 점프는 중력을 따릅니다.
- **툰 룩의 큐브 인형.** 캐릭터는 검은 선으로 평평하게 그린 큐브 인형입니다. 스튜디오는 무대와 그 옆의 에이전트로 열리고, ChatGPT, Claude 또는 본인 API 키를 연결해 씁니다.
- **무엇이든 실행 취소.** 에이전트가 한 변경 하나하나까지, 모든 편집이 실행 취소 한 단계입니다.

3.3의 전체 내용은 [변경 내역](CHANGELOG.md)에 있습니다.

## AI로 연출하기: 지켜보는 동안 에이전트가 장면을 짓습니다

같은 장면을 세 곳에서, 뷰포트에서 실시간으로 조종할 수 있습니다. ChatGPT, Anthropic,
OpenAI, Gemini, MiniMax, OpenRouter, CLIProxyAPI를 연결하세요.

| 방식 | 시작 | 용도 |
| --- | --- | --- |
| **Agent panel** | 스튜디오에서 `Cmd/Ctrl+B` | 뷰포트 옆에서 채팅하며 변경이 하나씩 들어가는 걸 봅니다. ChatGPT로 로그인하거나 본인 키를 씁니다. 몸 모션도 같은 로그인으로 돌아갑니다. |
| **MCP server** | `npx -y cozyclay mcp` | Claude Desktop, Claude Code, Cursor 등 모든 MCP 클라이언트. 에이전트가 지금 열어 둔 스튜디오의 장면을 고칩니다. |
| **Terminal** | `cclay live status --wait` | 실행 중인 스튜디오를 셸에서 조종하는 코딩 에이전트. 입출력은 JSON. |

```json
{ "mcpServers": { "cozyclay": { "command": "npx", "args": ["-y", "cozyclay", "mcp"] } } }
```

## 빠른 시작

```bash
npx cozyclay
```

설치는 이게 전부입니다. Node.js 22.19 이상과 Chromium 계열 브라우저가 필요합니다. GPU, Python,
모델 다운로드는 필요 없습니다. 스튜디오는 `http://127.0.0.1:5180/app/`에서 열립니다.

**터미널을 써 본 적이 없나요?** 앱을 내려받으세요. 처음 실행할 때 CozyClay를 내려받느라 몇 분 걸릴 수 있습니다.

- [macOS용 CozyClay](https://github.com/HaD0Yun/cozyclay-releases/releases/latest/download/CozyClay.dmg) (Apple silicon과 Intel, macOS 12 이상)
- [Windows용 CozyClay](https://github.com/HaD0Yun/CozyClay/releases/download/windows-installer/CozyClay-Setup.exe) (Windows가 "Windows의 PC 보호" 창을 띄우면 추가 정보, 실행을 차례로 누르세요)

> **AI 에이전트에게 설치를 맡기시나요?** 이 저장소 링크를 건네세요. 안내는
> [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md)에 있습니다.

<details>
<summary><b>업데이트</b></summary>

- 새 릴리스가 나오면 터미널에 한 줄이 찍히고, 스튜디오 상단 바에 **Update** 칩이 뜹니다(소스 클론은 그 한 줄만 받습니다). 둘 다 CozyClay를 설치하고 실행한 방식에 맞는 단계를 알려 줍니다.

  | 설치 방식 | 단계 |
  |---|---|
  | `npx cozyclay` | 종료하고 `npx cozyclay@latest` 실행 |
  | `npm install -g cozyclay` | 칩의 **Update now**, 또는 `npm install -g cozyclay@latest` |
  | 프로젝트 안에서 `npm install cozyclay` | 그 프로젝트에서 `npm update cozyclay` |
  | 설치 프로그램 또는 데스크톱 앱 | CozyClay를 닫고 다시 열기 |
  | 스토어 패키지 | 스토어에서 업데이트 |
  | 소스 클론 | `git pull` |
  | 그 밖의 방식 | 설치한 방식 그대로 `cozyclay@latest`로 다시 시작 |

- `npm install -g cozyclay` 뒤에는 **Update now**가 레지스트리에서 최신 릴리스를 찾아 설치합니다. **Restart now**는 같은 터미널에서 새 버전을 시작합니다. 스튜디오에서 다시 시작할 수 없으면 칩이 그렇다고 말하고 명령을 알려 줍니다.
- Windows에서는 칩이 복사할 명령을 대신 보여 줍니다. 원클릭 업데이트는 일부러 꺼 두었습니다.
- `cclay update`는 터미널에서 최신 릴리스를 전역 설치합니다.
- 한 번만 확인을 끄려면 `--no-update-check` 또는 `COZYCLAY_NO_UPDATE_CHECK=1`을 씁니다. 계속 끄려면 `cclay update --off`, 다시 켜려면 `cclay update --on`입니다.

</details>

<details>
<summary><b>소스에서 실행</b></summary>

```bash
git clone https://github.com/HaD0Yun/CozyClay.git && cd CozyClay
npm install
npm run dev     # http://127.0.0.1:5180/app/
npm test
```

기여 규칙은 [`AGENTS.md`](AGENTS.md)에 있습니다. 풀 리퀘스트는 `main`으로 여세요. 처음 기여하는 분은 풀 리퀘스트에 댓글을 달아 [CLA](CLA.md)에 서명합니다.

</details>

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
| [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md) | AI 에이전트를 위해 쓴 설치·실행·연결 안내 |
| [`docs/agent-cli.md`](docs/agent-cli.md) | `cclay live`, 모델 제공자, 세션 |
| [`mcp/README.md`](mcp/README.md) | MCP 도구와 라이브 프로토콜 |
| [`docs/studio-ui-ia.md`](docs/studio-ui-ia.md) | 모든 컨트롤과 그 위치 |
| [`docs/motion3-agent-guide.md`](docs/motion3-agent-guide.md) | 이전 모션 엔진(MCP, `cclay live`, `COZYCLAY_MOTION_ENGINE=old`)의 모션 스펙, 컴파일, QA |
| [`docs/privacy.md`](docs/privacy.md) | 익명 텔레메트리와 끄는 방법(`cclay telemetry off`) |
| [`AGENTS.md`](AGENTS.md) | 기여 규칙 |

## 에이전트 스킬

이 저장소는 [`.agents/plugins/`](.agents/plugins/marketplace.json) 아래에 에이전트를 가리지 않는 플러그인 마켓플레이스를 담고 있습니다. 브라우저 프리비즈(블로킹, 포즈, 카메라, 컷)용 스킬, 코딩 에이전트에서 CozyClay MCP를 조종하는 스킬, 그리고 `npx -y cozyclay mcp`를 실행하는 `.mcp.json`이 들어 있습니다.

`.agents/plugins`를 지원하는 에이전트에서는 이 저장소를 마켓플레이스로 추가하고 거기서 `cozyclay` 플러그인을 설치하세요. Claude Code나 Codex 매니페스트를 읽는 호스트를 위해 같은 플러그인이 [`plugins/cozyclay`](plugins/cozyclay)에도 있습니다(예: `/plugin install cozyclay --marketplace HaD0Yun/CozyClay`). 어떤 에이전트든 자세한 설치·실행 안내는 [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md)에 있습니다.

## 첫 샷을 짜 보세요

무료, 오픈소스, 1분 안에 브라우저에서 돌아갑니다: `npx cozyclay`.
질문과 테이크는 [Discord](https://discord.gg/HFmXEPnv95)에 올려 주세요. 버그를 찾았거나 원하는 기능이 있나요?
[이슈를 열어 주세요](https://github.com/HaD0Yun/CozyClay/issues).

## License

AGPL-3.0-or-later. [`LICENSE`](LICENSE), [`LICENSING.md`](LICENSING.md),
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md)를 보세요. 만든 사람: [Doyun](https://github.com/HaD0Yun),
[NomaDamas](https://github.com/NomaDamas) 소속.
