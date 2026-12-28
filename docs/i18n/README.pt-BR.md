<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.ko.md">한국어</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <b>Português (BR)</b> ·
  <a href="README.ru.md">Русский</a>
</p>

<h1 align="center">CozyClay</h1>

<h3 align="center">O ambiente 3D feito para agentes de código</h3>

<p align="center">
  <b>Um editor Three.js com servidor MCP integrado.</b><br>
  Conte uma cena ao Claude Code ou ao Codex. Ele escreve um único arquivo Three.js e você vê a cena aparecer.<br>
  Mova objetos à mão, defina a câmera e os cortes e exporte o filme. Grátis e de código aberto.
</p>

<p align="center">
  <a href="#início-rápido"><b>Instalar o CozyClay</b></a> ·
  <a href="https://cozyclay.org">cozyclay.org</a> ·
  <a href="https://discord.gg/CDKmnABgMk">Discord</a> ·
  <a href="../../CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <a href="../../LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
</p>

<p align="center">
  <img src="../../docs/images/readme/agent-builds.webp" alt="Um agente de código constrói um farol na tempestade, um salvamento de cada vez." width="100%">
  <br>
  <sub>Um agente de código constrói um farol na tempestade, um salvamento de cada vez.</sub>
</p>

> **Este repositório é o 3D Studio de código aberto** (blocking, poses, câmera e cortes no navegador).
> **CozyClay Desktop** (o app para Mac com canvas, agente e contas de vídeo com IA) é um produto separado e não é desenvolvido aqui.
> Dúvidas, bugs e Early Access do Desktop: **[entre no Discord](https://discord.gg/CDKmnABgMk)**.

## Como funciona

1. **Conte a cena ao seu agente.** Claude Code, Codex ou qualquer cliente MCP escreve a cena em um único arquivo Three.js. Cada salvamento aparece no editor aberto. Por MCP ou pela CLI, ele também pode definir planos, mover objetos e exportar.
2. **Assuma o controle.** Mova objetos, faça poses, desenhe o trajeto da câmera e marque os cortes. Suas mudanças ficam ao lado do arquivo e continuam lá quando o agente o reescreve.
3. **Exporte a referência.** A linha do tempo inteira em vídeo, profundidade ou desfoque e mosaico (mp4). Entregue a um modelo de vídeo como o Seedance.

<p align="center">
  <img src="../../docs/images/readme/hand-edit.webp" alt="Mova o barco à mão e deixe o agente reescrever o código. O barco fica onde você o colocou." width="100%">
  <br>
  <sub>Mova o barco à mão e deixe o agente reescrever o código. O barco fica onde você o colocou.</sub>
</p>

<p align="center">
  <img src="../../docs/images/readme/agent-scenes.webp" alt="Cenas que um agente de código escreveu no CozyClay 4.0. Cada uma é um único arquivo Three.js." width="100%">
  <br>
  <sub>Cenas que um agente de código escreveu no CozyClay 4.0. Cada uma é um único arquivo Three.js.</sub>
</p>

## Início rápido

<!-- 4.0 release: remove this note and put npm first (docs/releasing.md) -->
> **A 4.0 ainda não está no npm.** Esta página descreve a 4.0. Até o lançamento, `npx cozyclay` instala a 3.3.10 e os plugins abaixo não iniciam. Para usar a 4.0 hoje, rode a partir do código-fonte.

Você precisa do Node.js 22.19 ou mais novo e de um navegador Chromium.

### A partir do código-fonte

```sh
git clone https://github.com/HaD0Yun/CozyClay.git
cd CozyClay
npm ci
npm run build:scene
node bin/cozyclay.mjs
```

Isso abre a cena de exemplo. Para criar a sua, vá até a pasta do seu projeto e conecte seu agente.

```sh
# Claude Code
claude mcp add cozyclay -- node /path/to/CozyClay/bin/cozyclay.mjs mcp

# Codex
codex mcp add cozyclay -- node /path/to/CozyClay/bin/cozyclay.mjs mcp
```

Depois peça uma cena:

```text
Faça uma cena de três planos de um farol na tempestade e me passe o link do editor.
```

O código da cena roda no seu navegador. Abra só arquivos em que você confia.

### Pelo npm, quando a 4.0 sair

```sh
npx cozyclay
```

Abre o `scene/content.js` da pasta atual ou, se não houver, o exemplo. Com o plugin, seu agente monta a cena enquanto você acompanha.

```sh
# Claude Code
claude plugin marketplace add HaD0Yun/CozyClay
claude plugin install cozyclay@cozyclay

# Codex
codex plugin marketplace add HaD0Yun/CozyClay
codex plugin add cozyclay@cozyclay
```

Os aplicativos publicados podem ser diferentes desta versão. [macOS](https://github.com/HaD0Yun/cozyclay-releases/releases/latest/download/CozyClay.dmg) · [Windows](https://github.com/HaD0Yun/CozyClay/releases/download/windows-installer/CozyClay-Setup.exe) · [npm](https://www.npmjs.com/package/cozyclay)

## Guias

| Leia | Para |
| --- | --- |
| [Greybox to AI video](https://cozyclay.org/greybox-to-video/) | Por que um blockout cinza é a entrada mais confiável para um modelo de vídeo, e o ciclo de montar e depois gerar |
| [Seedance 2.5 camera control](https://cozyclay.org/seedance-camera-control/) | Ter a mesma câmera em todo take com um clipe de referência |
| [Previs software compared](https://cozyclay.org/previs-software/) | Ferramentas de previs gratuitas, de código aberto e no navegador, lado a lado |
| [Camera control for AI video](https://cozyclay.org/ai-camera-control/) | Por que prompts de câmera se desviam e o que os modelos realmente aceitam |

## Documentação

| Leia | Para |
| --- | --- |
| [`INSTALL_FOR_AGENTS.md`](../../INSTALL_FOR_AGENTS.md) | Instalar, rodar e conectar, escrito para agentes de IA |
| [`docs/agent-cli.md`](../agent-cli.md) | `cclay scene` |
| [`mcp/README.md`](../../mcp/README.md) | Ferramentas MCP e o protocolo ao vivo |
| [`scene/README.md`](../../scene/README.md) | `cclay-scene` |
| [`docs/privacy.md`](../privacy.md) | Telemetria anônima e como desligar (`cclay telemetry off`) |

As regras de contribuição estão em [`AGENTS.md`](../../AGENTS.md). Abra pull requests para `main`. Quem contribui pela primeira vez assina o [CLA](../../CLA.md) comentando no próprio pull request.

## Licença

AGPL-3.0-or-later. Veja [`LICENSE`](../../LICENSE), [`LICENSING.md`](../../LICENSING.md) e
[`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md). Feito por [Doyun Ha](https://github.com/HaD0Yun).
