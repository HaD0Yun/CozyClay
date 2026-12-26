<p align="center">
  <img src="../../docs/images/cozyclay-banner-readme.jpg" alt="CozyClay" width="100%">
</p>

<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.ko.md">한국어</a> ·
  <a href="README.ja.md">日本語</a> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <b>Español</b> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.pt-BR.md">Português (BR)</a> ·
  <a href="README.ru.md">Русский</a>
</p>

<h1 align="center">Planifica el plano en 3D y luego genéralo</h1>

<p align="center">
  Previs gratis y de código abierto. Cuéntale la escena al agente, fija la cámara y los cortes<br>
  y exporta una referencia que el modelo de video de IA sigue.
</p>

<p align="center">
  <a href="#inicio-rápido"><b>Instalar CozyClay</b></a> ·
  <a href="https://cozyclay.org">cozyclay.org</a> ·
  <a href="https://discord.gg/CDKmnABgMk">Discord</a> ·
  <a href="../../CHANGELOG.md">Registro de cambios</a>
</p>

> **Este repositorio es el 3D Studio de código abierto** (bloqueo, poses, cámara y cortes en el navegador).
> **CozyClay Desktop** (la app para Mac con lienzo, agente y cuentas de vídeo con IA) es un producto aparte y no se desarrolla aquí.
> Preguntas, errores y Early Access de Desktop: **[únete al Discord](https://discord.gg/CDKmnABgMk)**.

<p align="center">
  <a href="../../LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
</p>

<p align="center">
  <a href="https://cozyclay.org"><img src="../../docs/images/readme-hero.gif" alt="Izquierda: una persecución nocturna planificada en CozyClay 3.3. Derecha: la toma de Seedance 2.5 hecha a partir de ella." width="100%"></a>
  <br>
  <sub><b>Izquierda:</b> previs en CozyClay 3.3. <b>Derecha:</b> la toma de Seedance 2.5 hecha a partir de ella.</sub>
</p>

<table>
  <tr>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-stones.gif" alt="Piedras para cruzar: previs arriba, toma de Seedance 2.5 abajo" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-wheelbarrow.gif" alt="Carretilla en rampa: previs arriba, toma de Seedance 2.5 abajo" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-subway.gif" alt="Breakdance en el metro: previs arriba, toma de Seedance 2.5 abajo" width="100%"></a></td>
  </tr>
  <tr>
    <td align="center"><sub>Piedras para cruzar</sub></td>
    <td align="center"><sub>Carretilla en rampa</sub></td>
    <td align="center"><sub>Breakdance en el metro</sub></td>
  </tr>
</table>

<p align="center"><sub>Arriba: previs. Abajo: la toma. Clips completos en <a href="https://cozyclay.org">cozyclay.org</a>.</sub></p>

## Inicio rápido

Necesitas Node.js 22.19 o posterior y un navegador Chromium. Este comando abre el editor.

```sh
npx cozyclay
```

Para que un agente de programación construya la escena mientras miras, añade el complemento.

```sh
# Claude Code
claude plugin marketplace add HaD0Yun/CozyClay
claude plugin install cozyclay@cozyclay

# Codex
codex plugin marketplace add HaD0Yun/CozyClay
codex plugin add cozyclay@cozyclay
```

Crea la escena en un solo archivo de Three.js y comprueba cada cambio al guardar. Ajusta las trayectorias de cámara y los cortes y exporta toda la secuencia como vídeo o mapa de profundidad animado.

Con Node.js 22.19 o posterior, ejecuta estos comandos en la raíz del repositorio.

```sh
npm ci
npm run dev
```

Abre <http://127.0.0.1:5180/scene/>. Usa solo código de confianza en `scene/content.js`. Para conectar un agente externo, ejecuta este comando en otra terminal y añade la configuración que imprime a tu cliente.

```sh
node bin/scene/cli.mjs config --port 5180
```

Las aplicaciones publicadas pueden diferir de esta rama. [macOS](https://github.com/HaD0Yun/cozyclay-releases/releases/latest/download/CozyClay.dmg) · [Windows](https://github.com/HaD0Yun/CozyClay/releases/download/windows-installer/CozyClay-Setup.exe) · [npm](https://www.npmjs.com/package/cozyclay)

## Guías

| Leer | Para |
| --- | --- |
| [Greybox to AI video](https://cozyclay.org/greybox-to-video/) | Por qué un blockout gris es la entrada más fiable para un modelo de video, y el ciclo de planificar y luego generar |
| [Seedance 2.5 camera control](https://cozyclay.org/seedance-camera-control/) | Obtener la misma cámara en cada toma con un clip de referencia |
| [Previs software compared](https://cozyclay.org/previs-software/) | Herramientas de previs gratuitas, de código abierto y en el navegador, comparadas |
| [Camera control for AI video](https://cozyclay.org/ai-camera-control/) | Por qué los prompts de cámara se desvían y qué aceptan realmente los modelos |

## Documentación

| Leer | Para |
| --- | --- |
| [`INSTALL_FOR_AGENTS.md`](../../INSTALL_FOR_AGENTS.md) | Instalar, ejecutar y conectar, escrito para agentes de IA |
| [`docs/agent-cli.md`](../agent-cli.md) | `cclay scene` |
| [`mcp/README.md`](../../mcp/README.md) | Herramientas MCP y el protocolo en vivo |
| [`scene/README.md`](../../scene/README.md) | `cclay-scene` |
| [`docs/privacy.md`](../privacy.md) | Telemetría anónima y cómo desactivarla (`cclay telemetry off`) |

Las reglas de contribución están en [`AGENTS.md`](../../AGENTS.md). Abre los pull requests contra `main`. Quienes contribuyen por primera vez firman el [CLA](../../CLA.md) comentando en su pull request.

## Skills para agentes

El complemento ejecuta `npx cozyclay mcp` en el directorio del proyecto y no abre ningún puerto hasta que se guarda una escena. [`plugins/cozyclay`](../../plugins/cozyclay) · [`.agents/plugins`](../../.agents/plugins/marketplace.json) · [`INSTALL_FOR_AGENTS.md`](../../INSTALL_FOR_AGENTS.md)

## Licencia

AGPL-3.0-or-later. Consulta [`LICENSE`](../../LICENSE), [`LICENSING.md`](../../LICENSING.md) y
[`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md). Hecho por [Doyun Ha](https://github.com/HaD0Yun).
