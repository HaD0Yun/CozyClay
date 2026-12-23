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
  <a href="https://cozyclay.org"><img src="../../docs/images/readme-hero.gif" alt="À esquerda: uma perseguição noturna montada no CozyClay 3.3. À direita: o take do Seedance 2.5 feito a partir dela." width="100%"></a>
  <br>
  <sub><b>À esquerda:</b> previs no CozyClay 3.3. <b>À direita:</b> o take do Seedance 2.5 feito a partir dela.</sub>
</p>

<table>
  <tr>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-stones.gif" alt="Pedras no caminho: previs em cima, take do Seedance 2.5 embaixo" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-wheelbarrow.gif" alt="Carrinho de mão na rampa: previs em cima, take do Seedance 2.5 embaixo" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-subway.gif" alt="Breakdance no metrô: previs em cima, take do Seedance 2.5 embaixo" width="100%"></a></td>
  </tr>
  <tr>
    <td align="center"><sub>Pedras no caminho</sub></td>
    <td align="center"><sub>Carrinho de mão na rampa</sub></td>
    <td align="center"><sub>Breakdance no metrô</sub></td>
  </tr>
</table>

<p align="center"><sub>Em cima: previs. Embaixo: o take. Clipes completos em <a href="https://cozyclay.org">cozyclay.org</a>.</sub></p>

## Início rápido

Requer Node.js 22.19 ou mais recente e um navegador Chromium. Este comando abre o editor.

```sh
npx cozyclay
```

Para que um agente de código monte a cena enquanto você acompanha, adicione o plugin.

```sh
# Claude Code
claude plugin marketplace add HaD0Yun/CozyClay
claude plugin install cozyclay@cozyclay

# Codex
codex plugin marketplace add HaD0Yun/CozyClay
codex plugin add cozyclay@cozyclay
```

Crie uma cena em um único arquivo Three.js e confira o resultado a cada vez que salvar. Ajuste os trilhos de câmera e os cortes e exporte toda a sequência como vídeo ou vídeo de profundidade.

Use o Node.js 22.19 ou mais recente para executar estes comandos na raiz do repositório.

```sh
npm ci
npm run dev
```

Abra <http://127.0.0.1:5180/scene/>. Use apenas código confiável em `scene/content.js`. Para conectar um agente externo, execute o comando a seguir em outro terminal e adicione a configuração gerada ao seu cliente.

```sh
node bin/scene/cli.mjs config --port 5180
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

## Skills para agentes

O plugin executa `npx cozyclay mcp` no diretório do projeto e não abre nenhuma porta até que uma cena seja salva. [`plugins/cozyclay`](../../plugins/cozyclay) · [`.agents/plugins`](../../.agents/plugins/marketplace.json) · [`INSTALL_FOR_AGENTS.md`](../../INSTALL_FOR_AGENTS.md)

## Licença

AGPL-3.0-or-later. Veja [`LICENSE`](../../LICENSE), [`LICENSING.md`](../../LICENSING.md) e
[`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md). Feito por [Doyun Ha](https://github.com/HaD0Yun).
