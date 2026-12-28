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
  <b>Français</b> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.pt-BR.md">Português (BR)</a> ·
  <a href="README.ru.md">Русский</a>
</p>

<h1 align="center">Mettez le plan en place en 3D, puis générez-le</h1>

<p align="center">
  Une previs gratuite et open source. Décrivez la scène à l'agent, réglez la caméra et les coupes,<br>
  puis exportez une référence que le modèle vidéo IA suit.
</p>

<p align="center">
  <a href="#démarrage-rapide"><b>Installer CozyClay</b></a> ·
  <a href="https://cozyclay.org">cozyclay.org</a> ·
  <a href="https://discord.gg/CDKmnABgMk">Discord</a> ·
  <a href="../../CHANGELOG.md">Journal des modifications</a>
</p>

> **Ce dépôt est le 3D Studio open source** (blocking, poses, caméra et coupes dans le navigateur).
> **CozyClay Desktop** (l’app Mac avec canevas, agent et comptes vidéo IA) est un produit distinct et n’est pas développé ici.
> Questions, bugs et Early Access pour Desktop : **[rejoignez le Discord](https://discord.gg/CDKmnABgMk)**.

<p align="center">
  <a href="../../LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
</p>

<p align="center">
  <img src="../../docs/images/readme/editor-4.gif" alt="L’éditeur CozyClay 4.0 : un camion suit une trajectoire dessinée pendant que la caméra avance sur son rail" width="100%">
  <br>
  <sub>L’éditeur 4.0. Un camion et la caméra suivent chacun leur trajectoire, avec l’image de la caméra de tournage en bas.</sub>
</p>

<p align="center">
  <img src="../../docs/images/readme/scenes-4.gif" alt="Huit scènes animées : un coup d’échecs, une galaxie, un train à vapeur, des méduses, un bonsaï, une serre spatiale, un œil derrière un hublot, des pulls pliés" width="100%">
  <br>
  <sub>Des scènes écrites par un agent de code dans CozyClay 4.0. Chacune tient dans un seul fichier Three.js.</sub>
</p>

## Comment ça marche

1. **Décrivez la scène à votre agent.** Claude Code, Codex ou tout client MCP l’écrit dans un seul fichier Three.js. Chaque enregistrement apparaît dans l’éditeur ouvert.
2. **Reprenez la main.** Déplacez les objets, posez les personnages, dessinez la trajectoire de la caméra et placez les coupes. Vos modifications sont gardées à côté du fichier et restent quand l’agent le réécrit.
3. **Exportez la référence.** Toute la timeline en vidéo, en profondeur ou en flou et mosaïque (mp4). Donnez-la à un modèle vidéo comme Seedance.

<p align="center">
  <a href="https://cozyclay.org"><img src="../../docs/images/readme-hero.gif" alt="À gauche : une poursuite de nuit mise en place dans CozyClay 3.3. À droite : la prise Seedance 2.5 réalisée à partir de celle-ci." width="100%"></a>
  <br>
  <sub><b>À gauche :</b> previs CozyClay 3.3. <b>À droite :</b> la prise Seedance 2.5 réalisée à partir de celle-ci.</sub>
</p>

## Démarrage rapide

<!-- 4.0 release: remove this note and put npm first (docs/releasing.md) -->
> **La 4.0 n’est pas encore sur npm.** Cette page décrit la 4.0. Avant sa sortie, `npx cozyclay` installe la 3.3.10 et les modules ci-dessous ne démarrent pas. Pour utiliser la 4.0 dès aujourd’hui, lancez-la depuis les sources.

Il faut Node.js 22.19 ou plus récent et un navigateur Chromium.

### Depuis les sources

```sh
git clone https://github.com/HaD0Yun/CozyClay.git
cd CozyClay
npm ci
npm run build:scene
node bin/cozyclay.mjs
```

La scène d’exemple s’ouvre. Pour créer la vôtre, allez dans le dossier de votre projet et connectez votre agent.

```sh
# Claude Code
claude mcp add cozyclay -- node /path/to/CozyClay/bin/cozyclay.mjs mcp

# Codex
codex mcp add cozyclay -- node /path/to/CozyClay/bin/cozyclay.mjs mcp
```

Demandez ensuite une scène :

```text
Fais une scène en trois plans d’un phare dans la tempête et donne-moi le lien de l’éditeur.
```

Le code de la scène s’exécute dans votre navigateur. N’ouvrez que des fichiers de confiance.

### Depuis npm, après la sortie de la 4.0

```sh
npx cozyclay
```

Ouvre `scene/content.js` du dossier courant, ou l’exemple. Avec le module, votre agent construit la scène sous vos yeux.

```sh
# Claude Code
claude plugin marketplace add HaD0Yun/CozyClay
claude plugin install cozyclay@cozyclay

# Codex
codex plugin marketplace add HaD0Yun/CozyClay
codex plugin add cozyclay@cozyclay
```

Les applications publiées peuvent différer de cette branche. [macOS](https://github.com/HaD0Yun/cozyclay-releases/releases/latest/download/CozyClay.dmg) · [Windows](https://github.com/HaD0Yun/CozyClay/releases/download/windows-installer/CozyClay-Setup.exe) · [npm](https://www.npmjs.com/package/cozyclay)

## Guides

| Lire | Pour |
| --- | --- |
| [Greybox to AI video](https://cozyclay.org/greybox-to-video/) | Pourquoi un blockout gris est l'entrée la plus fiable pour un modèle vidéo, et la boucle mettre en place puis générer |
| [Seedance 2.5 camera control](https://cozyclay.org/seedance-camera-control/) | Obtenir la même caméra à chaque prise avec un clip de référence |
| [Previs software compared](https://cozyclay.org/previs-software/) | Outils de previs gratuits, open source et dans le navigateur, côte à côte |
| [Camera control for AI video](https://cozyclay.org/ai-camera-control/) | Pourquoi les prompts de caméra dérivent et ce que les modèles acceptent vraiment |

## Documentation

| Lire | Pour |
| --- | --- |
| [`INSTALL_FOR_AGENTS.md`](../../INSTALL_FOR_AGENTS.md) | Installer, lancer et connecter, écrit pour les agents IA |
| [`docs/agent-cli.md`](../agent-cli.md) | `cclay scene` |
| [`mcp/README.md`](../../mcp/README.md) | Outils MCP et protocole en direct |
| [`scene/README.md`](../../scene/README.md) | `cclay-scene` |
| [`docs/privacy.md`](../privacy.md) | Télémétrie anonyme et comment la désactiver (`cclay telemetry off`) |

Les règles de contribution sont dans [`AGENTS.md`](../../AGENTS.md). Ouvrez les pull requests vers `main`. Les nouveaux contributeurs signent le [CLA](../../CLA.md) en commentant leur pull request.

## Licence

AGPL-3.0-or-later. Voir [`LICENSE`](../../LICENSE), [`LICENSING.md`](../../LICENSING.md) et
[`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md). Créé par [Doyun Ha](https://github.com/HaD0Yun).
