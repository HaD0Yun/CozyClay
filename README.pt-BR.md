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
  <a href="https://cozyclay.org"><img src="docs/images/readme-hero.gif" alt="À esquerda: uma perseguição noturna montada no CozyClay 3.3. À direita: o take do Seedance 2.5 feito a partir dela." width="100%"></a>
  <br>
  <sub><b>À esquerda:</b> previs no CozyClay 3.3. <b>À direita:</b> o take do Seedance 2.5 feito a partir dela.</sub>
</p>

<table>
  <tr>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-stones.gif" alt="Pedras no caminho: previs em cima, take do Seedance 2.5 embaixo" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-wheelbarrow.gif" alt="Carrinho de mão na rampa: previs em cima, take do Seedance 2.5 embaixo" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-subway.gif" alt="Breakdance no metrô: previs em cima, take do Seedance 2.5 embaixo" width="100%"></a></td>
  </tr>
  <tr>
    <td align="center"><sub>Pedras no caminho</sub></td>
    <td align="center"><sub>Carrinho de mão na rampa</sub></td>
    <td align="center"><sub>Breakdance no metrô</sub></td>
  </tr>
</table>

<p align="center"><sub>Em cima: previs. Embaixo: o take. Clipes completos em <a href="https://cozyclay.org">cozyclay.org</a>.</sub></p>

## Por quê: um prompt de texto não consegue conter uma cena inteira

Cada take de vídeo com IA custa dinheiro, e um erro significa pagar de novo.

Tome essas decisões antes, em 3D, onde mudar sai barato. Depois o modelo de vídeo recebe o
plano como um vídeo de referência e um prompt lido da cena. Ele segue a sua marcação em vez de adivinhar.

| O que um prompt não consegue dizer | Onde você define |
| --- | --- |
| Onde cada um fica | **Stage** |
| Como se movem | **Move** |
| Onde está a câmera | **Shoot** |
| Quando corta | **Shoot** |

## Como funciona: stage, move, shoot, export

Uma cena, do início ao fim, na ordem em que uma equipe de filmagem trabalha: construir o lugar, encenar,
posicionar a câmera e entregar ao modelo de vídeo.

<table>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-stage.gif" alt="Stage: uma praça construída pelo agente" width="100%"><br>
      <b>1. Stage</b><br>
      Construa o lugar e o elenco. Diga ao agente o que tem ali, ou coloque os blocos você mesmo: prédios, objetos de cena, luzes e atores em figura de cubos.
    </td>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-move.gif" alt="Move: o entregador passa o pacote para o padeiro" width="100%"><br>
      <b>2. Move</b><br>
      Diga o que acontece, em uma frase. O agente transforma isso em movimento, confere que os pés ficam apoiados e as mãos ficam no que seguram, e coloca na timeline. Os objetos de cena se movem com os atores.
    </td>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-shoot.gif" alt="Shoot: três planos em uma timeline" width="100%"><br>
      <b>3. Shoot</b><br>
      Decida o que o público vê. Adicione planos na timeline, trace um trilho para a câmera percorrer ou siga um ator, e olhe pela lente para enquadrar cada um.
    </td>
  </tr>
</table>

**4. Export.** Entregue o plano ao modelo de vídeo. **File › Export** gera três arquivos. Segure Alt
(⌥ Option no Mac) para o pacote de quadros-chave, imagens de profundidade e normais, uma folha de storyboard e uma lista de cortes OTIO.

| Exportação | O que você recebe |
| --- | --- |
| **AI video reference** | Um vídeo de referência com mosaico e desfoque e um prompt com a ação de cada plano, em um zip |
| **Depth** | A timeline inteira como vídeo de profundidade, fumaça e vidro incluídos |
| **Video** | A timeline inteira como mp4 |

## Novidades do 3.3: sua câmera e seus cortes, o movimento natural de uma pessoa

Um modelo de vídeo copia tudo o que a referência mostra, inclusive as poses rígidas da figura de cubos. A exportação
AI video reference esconde a figura e mantém a câmera, os cortes e a marcação, para que o modelo interprete
a cena com o seu próprio movimento natural.

<p align="center">
  <img src="docs/images/readme/ref-3way.gif" alt="Previs, AI video reference e take do Seedance 2.5 do mesmo plano" width="100%">
  <br>
  <sub><b>Previs</b> montada, animada e filmada no CozyClay · <b>AI video reference</b> um quadro com mosaico leve a cada quatro, com desfoque de movimento entre eles · <b>Take do Seedance 2.5</b> mesma câmera, mesmos cortes, uma pessoa no lugar de um manequim</sub>
</p>

- **AI video reference (zip).** O vídeo de referência, um `prompt.txt` com o movimento de câmera e os cortes de cada plano, e a cena como dados. O agente que construiu a cena escreve o que acontece em cada plano e quando.
- **Escrito por um modelo, construído por um motor.** Descreva a ação. Um escritor de movimento planeja, e um motor determinístico gera cada quadro e verifica deslize dos pés, contatos e equilíbrio. As corridas seguem corredores capturados; os saltos seguem a gravidade.
- **Figuras de cubos em visual toon.** Os personagens são figuras de cubos, desenhadas chapadas com linhas pretas. O Studio abre no palco com o agente ao lado, e você usa o seu próprio ChatGPT, Claude ou chave de API.
- **Desfaça qualquer coisa.** Cada edição, incluindo cada mudança que o agente faz, é um passo de desfazer.

Tudo do 3.3 está no [changelog](CHANGELOG.md).

## Dirija com IA: seu agente constrói a cena enquanto você assiste

A mesma cena pode ser controlada de três lugares, ao vivo no viewport. Use ChatGPT, Anthropic,
OpenAI, Gemini, MiniMax, OpenRouter ou CLIProxyAPI.

| Interface | Início | Para |
| --- | --- | --- |
| **Agent panel** | `Cmd/Ctrl+B` no estúdio | Converse ao lado do viewport e veja cada mudança aparecer. Entre com o ChatGPT ou use sua própria chave; o movimento do corpo roda no mesmo login. |
| **MCP server** | `npx -y cozyclay mcp` | Claude Desktop, Claude Code, Cursor ou qualquer cliente MCP. O agente edita a cena no estúdio que você tem aberto. |
| **Terminal** | `cclay live status --wait` | Agentes de programação que controlam um estúdio em execução pelo shell, com entrada e saída em JSON. |

```json
{ "mcpServers": { "cozyclay": { "command": "npx", "args": ["-y", "cozyclay", "mcp"] } } }
```

## Início rápido

```bash
npx cozyclay
```

Essa é toda a instalação. Você precisa do Node.js 22.19 ou mais recente e de um navegador Chromium. Não precisa
de GPU, Python nem de baixar modelos. O estúdio abre em `http://127.0.0.1:5180/app/`.

**Nunca usou um terminal?** Baixe o app. A primeira inicialização baixa o CozyClay e pode levar alguns minutos.

- [CozyClay para macOS](https://github.com/HaD0Yun/cozyclay-releases/releases/latest/download/CozyClay.dmg) (Apple silicon e Intel, macOS 12 ou mais recente)
- [CozyClay para Windows](https://github.com/HaD0Yun/CozyClay/releases/download/windows-installer/CozyClay-Setup.exe) (se o Windows mostrar "O Windows protegeu o computador", escolha Mais informações e depois Executar assim mesmo)

> **Vai pedir para um agente de IA instalar?** Passe o link deste repositório. As instruções dele estão em
> [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md).

<details>
<summary><b>Atualização</b></summary>

- Quando sai uma versão, o terminal mostra uma linha e o estúdio mostra um chip **Update** na barra superior (um clone do código-fonte recebe só a linha). Eles indicam o passo certo para o jeito como você instalou e iniciou o CozyClay:

  | Instalado com | Passo |
  |---|---|
  | `npx cozyclay` | Feche e rode `npx cozyclay@latest` |
  | `npm install -g cozyclay` | **Update now** no chip, ou `npm install -g cozyclay@latest` |
  | `npm install cozyclay` em um projeto | `npm update cozyclay` nesse projeto |
  | o instalador ou o app de desktop | Feche o CozyClay e abra de novo |
  | o pacote da loja | Atualize na loja |
  | um clone do código-fonte | `git pull` |
  | qualquer outro jeito | Inicie de novo do jeito que instalou, com `cozyclay@latest` |

- Depois de `npm install -g cozyclay`, **Update now** consulta o registro pela versão mais recente e a instala. **Restart now** inicia a nova versão no mesmo terminal. Se o CozyClay não conseguir reiniciar pelo estúdio, o chip avisa e mostra o comando.
- No Windows o chip mostra o comando para copiar. A atualização com um clique fica desligada lá de propósito.
- `cclay update` instala a versão mais recente globalmente pelo terminal.
- Desligue a verificação por uma inicialização com `--no-update-check` ou `COZYCLAY_NO_UPDATE_CHECK=1`. Desligue de vez com `cclay update --off`, e ligue de novo com `cclay update --on`.

</details>

<details>
<summary><b>A partir do código-fonte</b></summary>

```bash
git clone https://github.com/HaD0Yun/CozyClay.git && cd CozyClay
npm install
npm run dev     # http://127.0.0.1:5180/app/
npm test
```

As regras de contribuição estão em [`AGENTS.md`](AGENTS.md). Abra pull requests para `main`. Quem contribui pela primeira vez assina o [CLA](CLA.md) comentando no próprio pull request.

</details>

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
| [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md) | Instalar, rodar e conectar, escrito para agentes de IA |
| [`docs/agent-cli.md`](docs/agent-cli.md) | `cclay live`, provedores de modelo, sessões |
| [`mcp/README.md`](mcp/README.md) | Ferramentas MCP e o protocolo ao vivo |
| [`docs/studio-ui-ia.md`](docs/studio-ui-ia.md) | Cada controle e onde ele fica |
| [`docs/motion3-agent-guide.md`](docs/motion3-agent-guide.md) | O motor de movimento antigo (MCP, `cclay live`, `COZYCLAY_MOTION_ENGINE=old`): especificações de movimento, compilação e QA |
| [`docs/privacy.md`](docs/privacy.md) | Telemetria anônima e como desligar (`cclay telemetry off`) |
| [`AGENTS.md`](AGENTS.md) | Regras de contribuição |

## Skills para agentes

Este repositório traz um marketplace de plugins independente de agente em [`.agents/plugins/`](.agents/plugins/marketplace.json): skills para previs no navegador (marcação, poses, câmeras, cortes) e para controlar o MCP do CozyClay a partir de um agente de programação, além de um `.mcp.json` incluído que roda `npx -y cozyclay mcp`.

Nos agentes que suportam `.agents/plugins`, adicione este repositório como marketplace e instale dele o plugin `cozyclay`. O mesmo plugin fica em [`plugins/cozyclay`](plugins/cozyclay) para hosts que leem manifestos do Claude Code ou do Codex (por exemplo `/plugin install cozyclay --marketplace HaD0Yun/CozyClay`). As notas detalhadas de instalação e execução para qualquer agente continuam em [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md).

## Monte seu primeiro plano

Grátis, de código aberto e rodando no seu navegador em menos de um minuto: `npx cozyclay`.
Perguntas e takes vão no [Discord](https://discord.gg/HFmXEPnv95). Achou um bug ou quer um recurso?
[Abra uma issue](https://github.com/HaD0Yun/CozyClay/issues).

## Licença

AGPL-3.0-or-later. Veja [`LICENSE`](LICENSE), [`LICENSING.md`](LICENSING.md) e
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md). Feito por [Doyun](https://github.com/HaD0Yun) na
[NomaDamas](https://github.com/NomaDamas).
