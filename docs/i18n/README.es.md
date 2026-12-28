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
  <img src="../../docs/images/readme/editor-4.gif" alt="El editor de CozyClay 4.0: un camión sigue un recorrido dibujado mientras la cámara avanza por su raíl" width="100%">
  <br>
  <sub>El editor 4.0. Un camión y la cámara, cada uno en su propio recorrido, con la imagen de la cámara de rodaje abajo.</sub>
</p>

<p align="center">
  <img src="../../docs/images/readme/scenes-4.gif" alt="Ocho escenas en movimiento: una jugada de ajedrez, una galaxia, un tren de vapor, medusas, un bonsái, un invernadero espacial, un ojo tras un ojo de buey, jerséis doblados" width="100%">
  <br>
  <sub>Escenas que un agente de programación escribió en CozyClay 4.0. Cada una es un solo archivo Three.js.</sub>
</p>

## Cómo funciona

1. **Cuéntale la escena a tu agente.** Claude Code, Codex o cualquier cliente MCP la escribe en un solo archivo Three.js. Cada guardado aparece en el editor abierto.
2. **Sigue tú a mano.** Mueve objetos, posa personajes, dibuja el recorrido de la cámara y marca los cortes. Tus cambios se guardan junto al archivo y se mantienen cuando el agente lo reescribe.
3. **Exporta la referencia.** Toda la línea de tiempo como vídeo, profundidad o desenfoque y mosaico (mp4). Dásela a un modelo de vídeo como Seedance.

<p align="center">
  <a href="https://cozyclay.org"><img src="../../docs/images/readme-hero.gif" alt="Izquierda: una persecución nocturna planificada en CozyClay 3.3. Derecha: la toma de Seedance 2.5 hecha a partir de ella." width="100%"></a>
  <br>
  <sub><b>Izquierda:</b> previs en CozyClay 3.3. <b>Derecha:</b> la toma de Seedance 2.5 hecha a partir de ella.</sub>
</p>

## Inicio rápido

<!-- 4.0 release: remove this note and put npm first (docs/releasing.md) -->
> **La 4.0 aún no está en npm.** Esta página describe la 4.0. Hasta su lanzamiento, `npx cozyclay` instala la 3.3.10 y los complementos de abajo no arrancan. Para usar la 4.0 hoy, ejecútala desde el código fuente.

Necesitas Node.js 22.19 o posterior y un navegador Chromium.

### Desde el código fuente

```sh
git clone https://github.com/HaD0Yun/CozyClay.git
cd CozyClay
npm ci
npm run build:scene
node bin/cozyclay.mjs
```

Se abre la escena de ejemplo. Para crear la tuya, ve a la carpeta de tu proyecto y conecta tu agente.

```sh
# Claude Code
claude mcp add cozyclay -- node /path/to/CozyClay/bin/cozyclay.mjs mcp

# Codex
codex mcp add cozyclay -- node /path/to/CozyClay/bin/cozyclay.mjs mcp
```

Después pide una escena:

```text
Haz una escena de tres planos de un faro en una tormenta y dame el enlace del editor.
```

El código de la escena se ejecuta en tu navegador. Abre solo archivos de confianza.

### Desde npm, cuando salga la 4.0

```sh
npx cozyclay
```

Abre `scene/content.js` de la carpeta actual o, si no existe, el ejemplo. Con el complemento, tu agente construye la escena mientras miras.

```sh
# Claude Code
claude plugin marketplace add HaD0Yun/CozyClay
claude plugin install cozyclay@cozyclay

# Codex
codex plugin marketplace add HaD0Yun/CozyClay
codex plugin add cozyclay@cozyclay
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

## Licencia

AGPL-3.0-or-later. Consulta [`LICENSE`](../../LICENSE), [`LICENSING.md`](../../LICENSING.md) y
[`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md). Hecho por [Doyun Ha](https://github.com/HaD0Yun).
