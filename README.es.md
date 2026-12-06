<p align="center">
  <img src="docs/images/cozyclay-banner-readme.jpg" alt="CozyClay" width="100%">
</p>

<p align="center">
  <a href="README.md">English</a> ·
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
  <a href="https://discord.gg/HFmXEPnv95">Discord</a> ·
  <a href="CHANGELOG.md">Registro de cambios</a>
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
  <a href="https://discord.gg/HFmXEPnv95"><img alt="Discord" src="https://img.shields.io/badge/discord-join-5865F2?logo=discord&logoColor=white"></a>
</p>

<p align="center">
  <a href="https://cozyclay.org"><img src="docs/images/readme-hero.gif" alt="Izquierda: una persecución nocturna planificada en CozyClay 3.3. Derecha: la toma de Seedance 2.5 hecha a partir de ella." width="100%"></a>
  <br>
  <sub><b>Izquierda:</b> previs en CozyClay 3.3. <b>Derecha:</b> la toma de Seedance 2.5 hecha a partir de ella.</sub>
</p>

<table>
  <tr>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-stones.gif" alt="Piedras para cruzar: previs arriba, toma de Seedance 2.5 abajo" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-wheelbarrow.gif" alt="Carretilla en rampa: previs arriba, toma de Seedance 2.5 abajo" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-subway.gif" alt="Breakdance en el metro: previs arriba, toma de Seedance 2.5 abajo" width="100%"></a></td>
  </tr>
  <tr>
    <td align="center"><sub>Piedras para cruzar</sub></td>
    <td align="center"><sub>Carretilla en rampa</sub></td>
    <td align="center"><sub>Breakdance en el metro</sub></td>
  </tr>
</table>

<p align="center"><sub>Arriba: previs. Abajo: la toma. Clips completos en <a href="https://cozyclay.org">cozyclay.org</a>.</sub></p>

## Por qué: un prompt de texto no puede contener una escena entera

Cada toma de video con IA cuesta dinero, y un fallo significa pagar otra vez.

Toma esas decisiones antes, en 3D, donde cambiarlas sale barato. Después el modelo de video recibe el
plano como un video de referencia y un prompt leído de la escena. Sigue tu puesta en escena en lugar de adivinar.

| Lo que un prompt no puede decir | Dónde lo fijas |
| --- | --- |
| Dónde está cada uno | **Stage** |
| Cómo se mueven | **Move** |
| Dónde está la cámara | **Shoot** |
| Cuándo corta | **Shoot** |

## Cómo funciona: stage, move, shoot, export

Una escena de principio a fin, en el orden en que trabaja un equipo de rodaje: construir el lugar, actuarlo,
ponerle la cámara y entregarlo al modelo de video.

<table>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-stage.gif" alt="Stage: una plaza de pueblo construida por el agente" width="100%"><br>
      <b>1. Stage</b><br>
      Construye el lugar y el reparto. Dile al agente qué hay, o coloca los bloques tú mismo: edificios, utilería, luces y actores con figura de cubos.
    </td>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-move.gif" alt="Move: el repartidor le entrega el paquete al panadero" width="100%"><br>
      <b>2. Move</b><br>
      Di lo que pasa, en una frase. El agente lo convierte en movimiento, comprueba que los pies queden apoyados y las manos sobre lo que sostienen, y lo pone en la línea de tiempo. La utilería se mueve con los actores.
    </td>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-shoot.gif" alt="Shoot: tres planos en una línea de tiempo" width="100%"><br>
      <b>3. Shoot</b><br>
      Decide qué ve el público. Añade planos a la línea de tiempo, traza un riel para que la cámara lo recorra o sigue a un actor, y mira por el lente para encuadrar cada uno.
    </td>
  </tr>
</table>

**4. Export.** Entrega el plano al modelo de video. **File › Export** da tres archivos. Mantén Alt
(⌥ Option en Mac) para el paquete de fotogramas clave, imágenes de profundidad y normales, una hoja de storyboard y una lista de cortes OTIO.

| Exportación | Qué obtienes |
| --- | --- |
| **AI video reference** | Un video de referencia con mosaico y desenfoque y un prompt con la acción de cada plano, en un zip |
| **Depth** | Toda la línea de tiempo como video de profundidad, humo y vidrio incluidos |
| **Video** | Toda la línea de tiempo como mp4 |

## Novedades de 3.3: tu cámara y tus cortes, el movimiento propio de una persona

Un modelo de video copia todo lo que muestra la referencia, incluidas las poses rígidas de la figura de cubos. La exportación
AI video reference oculta la figura y conserva la cámara, los cortes y la puesta en escena, para que el modelo actúe
la escena con su propio movimiento natural.

<p align="center">
  <img src="docs/images/readme/ref-3way.gif" alt="Previs, AI video reference y toma de Seedance 2.5 del mismo plano" width="100%">
  <br>
  <sub><b>Previs</b> preparada, animada y filmada en CozyClay · <b>AI video reference</b> un fotograma de mosaico ligero de cada cuatro, con un desenfoque de movimiento entre ellos · <b>Toma de Seedance 2.5</b> misma cámara, mismos cortes, una persona en lugar de un maniquí</sub>
</p>

- **AI video reference (zip).** El video de referencia, un `prompt.txt` con el movimiento de cámara y los cortes de cada plano, y la escena como datos. El agente que construyó la escena escribe qué pasa en cada plano y cuándo.
- **Escrito por un modelo, construido por un motor.** Describe la acción. Un escritor de movimiento la planifica y un motor determinista genera cada fotograma y comprueba el deslizamiento de pies, los contactos y el equilibrio. Las carreras siguen a corredores capturados; los saltos siguen la gravedad.
- **Figuras de cubos con aspecto toon.** Los personajes son figuras de cubos, dibujadas planas con líneas negras. El Studio se abre en el escenario con el agente al lado, y tú traes tu propio ChatGPT, Claude o clave de API.
- **Deshaz cualquier cosa.** Cada edición, incluido cada cambio que hace el agente, es un paso de deshacer.

Todo lo de 3.3 está en el [registro de cambios](CHANGELOG.md).

## Dirige con IA: tu agente construye la escena mientras miras

La misma escena se puede controlar desde tres lugares, en vivo en el viewport. Usa ChatGPT, Anthropic,
OpenAI, Gemini, MiniMax, OpenRouter o CLIProxyAPI.

| Superficie | Inicio | Para |
| --- | --- | --- |
| **Agent panel** | `Cmd/Ctrl+B` en el estudio | Chatea junto al viewport y mira cómo aparece cada cambio. Inicia sesión con ChatGPT o usa tu propia clave; el movimiento corporal funciona con el mismo inicio de sesión. |
| **MCP server** | `npx -y cozyclay mcp` | Claude Desktop, Claude Code, Cursor o cualquier cliente MCP. El agente edita la escena en el estudio que tienes abierto. |
| **Terminal** | `cclay live status --wait` | Agentes de programación que controlan un estudio en ejecución desde la shell, con entrada y salida en JSON. |

```json
{ "mcpServers": { "cozyclay": { "command": "npx", "args": ["-y", "cozyclay", "mcp"] } } }
```

## Inicio rápido

```bash
npx cozyclay
```

Esa es toda la instalación. Necesitas Node.js 22.19 o posterior y un navegador Chromium. No necesitas
GPU, Python ni descargar ningún modelo. El estudio se abre en `http://127.0.0.1:5180/app/`.

**¿Nunca has usado una terminal?** Descarga la app. El primer inicio descarga CozyClay y puede tardar unos minutos.

- [CozyClay para macOS](https://github.com/HaD0Yun/cozyclay-releases/releases/latest/download/CozyClay.dmg) (Apple silicon e Intel, macOS 12 o posterior)
- [CozyClay para Windows](https://github.com/HaD0Yun/CozyClay/releases/download/windows-installer/CozyClay-Setup.exe) (si Windows muestra "Windows protegió su PC", elige Más información y luego Ejecutar de todas formas)

> **¿Le pides a un agente de IA que lo instale?** Dale el enlace de este repositorio. Sus instrucciones están en
> [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md).

<details>
<summary><b>Actualizar</b></summary>

- Cuando sale una versión, la terminal imprime una línea y el estudio muestra un chip **Update** en la barra superior (un clon del código fuente solo recibe la línea). Ambos indican el paso que corresponde a cómo instalaste y arrancaste CozyClay:

  | Instalado con | Paso |
  |---|---|
  | `npx cozyclay` | Ciérralo y ejecuta `npx cozyclay@latest` |
  | `npm install -g cozyclay` | **Update now** en el chip, o `npm install -g cozyclay@latest` |
  | `npm install cozyclay` en un proyecto | `npm update cozyclay` en ese proyecto |
  | el instalador o la app de escritorio | Cierra CozyClay y ábrelo de nuevo |
  | el paquete de la tienda | Actualízalo en la tienda |
  | un clon del código fuente | `git pull` |
  | cualquier otra cosa | Arráncalo de nuevo como lo instalaste, con `cozyclay@latest` |

- Después de `npm install -g cozyclay`, **Update now** consulta el registro por la versión más reciente y la instala. **Restart now** arranca la nueva versión en la misma terminal. Si CozyClay no puede reiniciarse desde el estudio, el chip lo indica y muestra el comando.
- En Windows el chip muestra el comando para copiarlo. La actualización con un clic está desactivada ahí a propósito.
- `cclay update` instala la versión más reciente de forma global desde la terminal.
- Desactiva la comprobación para un arranque con `--no-update-check` o `COZYCLAY_NO_UPDATE_CHECK=1`. Desactívala para siempre con `cclay update --off` y vuelve a activarla con `cclay update --on`.

</details>

<details>
<summary><b>Desde el código fuente</b></summary>

```bash
git clone https://github.com/HaD0Yun/CozyClay.git && cd CozyClay
npm install
npm run dev     # http://127.0.0.1:5180/app/
npm test
```

Las reglas de contribución están en [`AGENTS.md`](AGENTS.md). Abre los pull requests contra `main`. Quienes contribuyen por primera vez firman el [CLA](CLA.md) comentando en su pull request.

</details>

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
| [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md) | Instalar, ejecutar y conectar, escrito para agentes de IA |
| [`docs/agent-cli.md`](docs/agent-cli.md) | `cclay live`, proveedores de modelos, sesiones |
| [`mcp/README.md`](mcp/README.md) | Herramientas MCP y el protocolo en vivo |
| [`docs/studio-ui-ia.md`](docs/studio-ui-ia.md) | Cada control y dónde está |
| [`docs/motion3-agent-guide.md`](docs/motion3-agent-guide.md) | El motor de movimiento anterior (MCP, `cclay live`, `COZYCLAY_MOTION_ENGINE=old`): especificaciones de movimiento, compilación y QA |
| [`docs/privacy.md`](docs/privacy.md) | Telemetría anónima y cómo desactivarla (`cclay telemetry off`) |
| [`AGENTS.md`](AGENTS.md) | Reglas de contribución |

## Skills para agentes

Este repositorio incluye un marketplace de plugins independiente del agente en [`.agents/plugins/`](.agents/plugins/marketplace.json): skills para previs en el navegador (puesta en escena, poses, cámaras, cortes) y para controlar el MCP de CozyClay desde un agente de programación, además de un `.mcp.json` incluido que ejecuta `npx -y cozyclay mcp`.

En los agentes compatibles con `.agents/plugins`, añade este repositorio como marketplace e instala desde él el plugin `cozyclay`. El mismo plugin está en [`plugins/cozyclay`](plugins/cozyclay) para los hosts que leen manifiestos de Claude Code o Codex (por ejemplo `/plugin install cozyclay --marketplace HaD0Yun/CozyClay`). Las notas detalladas de instalación y ejecución para cualquier agente siguen en [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md).

## Planifica tu primer plano

Gratis, de código abierto y funcionando en tu navegador en menos de un minuto: `npx cozyclay`.
Las preguntas y las tomas van en el [Discord](https://discord.gg/HFmXEPnv95). ¿Encontraste un error o quieres una función?
[Abre un issue](https://github.com/HaD0Yun/CozyClay/issues).

## Licencia

AGPL-3.0-or-later. Consulta [`LICENSE`](LICENSE), [`LICENSING.md`](LICENSING.md) y
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md). Hecho por [Doyun](https://github.com/HaD0Yun) en
[NomaDamas](https://github.com/NomaDamas).
