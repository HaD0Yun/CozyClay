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
  <a href="README.de.md">Deutsch</a> ·
  <b>Português (BR)</b> ·
  <a href="README.ru.md">Русский</a>
</p>

<h1 align="center">Monte a cena em 3D, depois gere o vídeo</h1>

<p align="center">
  Previs grátis e de código aberto. Conte a cena ao agente, defina a câmera e os cortes<br>
  e exporte uma referência que o modelo de vídeo de IA segue.
</p>

<p align="center">
  <a href="#início-rápido"><b>Instalar o CozyClay</b></a> ·
  <a href="https://cozyclay.org">cozyclay.org</a> ·
  <a href="https://discord.gg/CDKmnABgMk">Discord</a> ·
  <a href="../../CHANGELOG.md">Changelog</a>
</p>

> **Este repositório é o 3D Studio de código aberto** (blocking, poses, câmera e cortes no navegador).
> **CozyClay Desktop** (o app para Mac com canvas, agente e contas de vídeo com IA) é um produto separado e não é desenvolvido aqui.
> Dúvidas, bugs e Early Access do Desktop: **[entre no Discord](https://discord.gg/CDKmnABgMk)**.

<p align="center">
  <a href="../../LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
</p>

<p align="center">
  <img src="../../docs/images/readme/editor-4.gif" alt="O editor do CozyClay 4.0: um caminhão segue um trajeto desenhado enquanto a câmera anda no trilho" width="100%">
  <br>
  <sub>O editor 4.0. Um caminhão e a câmera, cada um no seu trajeto, com a imagem da câmera de filmagem embaixo.</sub>
</p>

<p align="center">
  <img src="../../docs/images/readme/scenes-4.gif" alt="Oito cenas em movimento: um lance de xadrez, uma galáxia, um trem a vapor, águas-vivas, um bonsai, uma estufa espacial, um olho atrás de uma escotilha, suéteres dobrados" width="100%">
  <br>
  <sub>Cenas que um agente de código escreveu no CozyClay 4.0. Cada uma é um único arquivo Three.js.</sub>
</p>

## Como funciona

1. **Conte a cena ao seu agente.** Claude Code, Codex ou qualquer cliente MCP escreve a cena em um único arquivo Three.js. Cada salvamento aparece no editor aberto.
2. **Assuma o controle.** Mova objetos, faça poses, desenhe o trajeto da câmera e marque os cortes. Suas mudanças ficam ao lado do arquivo e continuam lá quando o agente o reescreve.
3. **Exporte a referência.** A linha do tempo inteira em vídeo, profundidade ou desfoque e mosaico (mp4). Entregue a um modelo de vídeo como o Seedance.

<p align="center">
  <a href="https://cozyclay.org"><img src="../../docs/images/readme-hero.gif" alt="À esquerda: uma perseguição noturna montada no CozyClay 3.3. À direita: o take do Seedance 2.5 feito a partir dela." width="100%"></a>
  <br>
  <sub><b>À esquerda:</b> previs no CozyClay 3.3. <b>À direita:</b> o take do Seedance 2.5 feito a partir dela.</sub>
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
