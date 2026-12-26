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
  <a href="https://cozyclay.org"><img src="../../docs/images/readme-hero.gif" alt="À gauche : une poursuite de nuit mise en place dans CozyClay 3.3. À droite : la prise Seedance 2.5 réalisée à partir de celle-ci." width="100%"></a>
  <br>
  <sub><b>À gauche :</b> previs CozyClay 3.3. <b>À droite :</b> la prise Seedance 2.5 réalisée à partir de celle-ci.</sub>
</p>

<table>
  <tr>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-stones.gif" alt="Pas japonais : previs en haut, prise Seedance 2.5 en bas" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-wheelbarrow.gif" alt="Brouette sur une rampe : previs en haut, prise Seedance 2.5 en bas" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-subway.gif" alt="Breakdance dans le métro : previs en haut, prise Seedance 2.5 en bas" width="100%"></a></td>
  </tr>
  <tr>
    <td align="center"><sub>Pas japonais</sub></td>
    <td align="center"><sub>Brouette sur une rampe</sub></td>
    <td align="center"><sub>Breakdance dans le métro</sub></td>
  </tr>
</table>

<p align="center"><sub>En haut : la previs. En bas : la prise. Clips complets sur <a href="https://cozyclay.org">cozyclay.org</a>.</sub></p>

## Démarrage rapide

Il faut Node.js 22.19 ou plus récent et un navigateur Chromium. Cette commande ouvre l’éditeur.

```sh
npx cozyclay
```

Pour qu’un agent de code construise la scène sous vos yeux, ajoutez le module.

```sh
# Claude Code
claude plugin marketplace add HaD0Yun/CozyClay
claude plugin install cozyclay@cozyclay

# Codex
codex plugin marketplace add HaD0Yun/CozyClay
codex plugin add cozyclay@cozyclay
```

Créez une scène dans un seul fichier Three.js et vérifiez chaque modification dès son enregistrement. Ajustez les trajectoires de caméra et les coupes, puis exportez toute la séquence en vidéo ou en vidéo de profondeur.

À la racine du dépôt, exécutez ces commandes avec Node.js 22.19 ou une version ultérieure.

```sh
npm ci
npm run dev
```

Ouvrez <http://127.0.0.1:5180/scene/>. Utilisez uniquement du code de confiance dans `scene/content.js`. Pour connecter un agent externe, lancez cette commande dans un second terminal et ajoutez la configuration obtenue à votre client.

```sh
node bin/scene/cli.mjs config --port 5180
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

## Skills pour agents

Le module lance `npx cozyclay mcp` dans le dossier du projet et n’ouvre aucun port avant l’enregistrement d’une scène. [`plugins/cozyclay`](../../plugins/cozyclay) · [`.agents/plugins`](../../.agents/plugins/marketplace.json) · [`INSTALL_FOR_AGENTS.md`](../../INSTALL_FOR_AGENTS.md)

## Licence

AGPL-3.0-or-later. Voir [`LICENSE`](../../LICENSE), [`LICENSING.md`](../../LICENSING.md) et
[`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md). Créé par [Doyun Ha](https://github.com/HaD0Yun).
