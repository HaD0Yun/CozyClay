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
  <a href="https://discord.gg/HFmXEPnv95">Discord</a> ·
  <a href="CHANGELOG.md">Journal des modifications</a>
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
  <a href="https://discord.gg/HFmXEPnv95"><img alt="Discord" src="https://img.shields.io/badge/discord-join-5865F2?logo=discord&logoColor=white"></a>
</p>

<p align="center">
  <a href="https://cozyclay.org"><img src="docs/images/readme-hero.gif" alt="À gauche : une poursuite de nuit mise en place dans CozyClay 3.3. À droite : la prise Seedance 2.5 réalisée à partir de celle-ci." width="100%"></a>
  <br>
  <sub><b>À gauche :</b> previs CozyClay 3.3. <b>À droite :</b> la prise Seedance 2.5 réalisée à partir de celle-ci.</sub>
</p>

<table>
  <tr>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-stones.gif" alt="Pas japonais : previs en haut, prise Seedance 2.5 en bas" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-wheelbarrow.gif" alt="Brouette sur une rampe : previs en haut, prise Seedance 2.5 en bas" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-subway.gif" alt="Breakdance dans le métro : previs en haut, prise Seedance 2.5 en bas" width="100%"></a></td>
  </tr>
  <tr>
    <td align="center"><sub>Pas japonais</sub></td>
    <td align="center"><sub>Brouette sur une rampe</sub></td>
    <td align="center"><sub>Breakdance dans le métro</sub></td>
  </tr>
</table>

<p align="center"><sub>En haut : la previs. En bas : la prise. Clips complets sur <a href="https://cozyclay.org">cozyclay.org</a>.</sub></p>

## Pourquoi : un prompt texte ne peut pas contenir toute une scène

Chaque prise de vidéo IA coûte de l'argent, et un raté signifie payer à nouveau.

Prenez ces décisions d'abord, en 3D, là où les changer ne coûte presque rien. Le modèle vidéo reçoit ensuite
le plan sous forme de vidéo de référence et d'un prompt tiré de la scène. Il suit votre mise en place au lieu de deviner.

| Ce qu'un prompt ne peut pas dire | Où vous le réglez |
| --- | --- |
| Où chacun se tient | **Stage** |
| Comment ils bougent | **Move** |
| Où est la caméra | **Shoot** |
| Quand ça coupe | **Shoot** |

## Comment ça marche : stage, move, shoot, export

Une scène, du début à la fin, dans l'ordre où travaille une équipe de tournage : construire le lieu, le jouer,
y placer la caméra, puis le confier au modèle vidéo.

<table>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-stage.gif" alt="Stage : une place de village construite par l'agent" width="100%"><br>
      <b>1. Stage</b><br>
      Construisez le lieu et la distribution. Dites à l'agent ce qui s'y trouve, ou posez les blocs vous-même : bâtiments, accessoires, lumières et acteurs en figurines de cubes.
    </td>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-move.gif" alt="Move : le coursier remet le colis au boulanger" width="100%"><br>
      <b>2. Move</b><br>
      Dites ce qui se passe, en une phrase. L'agent le transforme en mouvement, vérifie que les pieds restent posés et que les mains restent sur ce qu'elles tiennent, puis le place sur la timeline. Les accessoires bougent avec les acteurs.
    </td>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-shoot.gif" alt="Shoot : trois plans sur une même timeline" width="100%"><br>
      <b>3. Shoot</b><br>
      Décidez de ce que voit le public. Ajoutez des plans sur la timeline, posez un rail que la caméra parcourt ou suivez un acteur, et regardez dans l'objectif pour cadrer chacun.
    </td>
  </tr>
</table>

**4. Export.** Confiez le plan au modèle vidéo. **File › Export** donne trois fichiers. Maintenez Alt
(⌥ Option sur Mac) pour le pack d'images clés, les images de profondeur et de normales, une planche de storyboard et une liste de coupes OTIO.

| Export | Ce que vous obtenez |
| --- | --- |
| **AI video reference** | Une vidéo de référence en mosaïque et flou et un prompt avec l'action de chaque plan, dans un zip |
| **Depth** | Toute la timeline en vidéo de profondeur, fumée et verre compris |
| **Video** | Toute la timeline en mp4 |

## Nouveau dans 3.3 : votre caméra et vos coupes, le mouvement propre d'une personne

Un modèle vidéo copie tout ce que montre la référence, y compris les poses raides de la figurine de cubes. L'export
AI video reference masque la figurine et conserve la caméra, les coupes et la mise en place, pour que le modèle joue
la scène avec son propre mouvement naturel.

<p align="center">
  <img src="docs/images/readme/ref-3way.gif" alt="Previs, AI video reference et prise Seedance 2.5 du même plan" width="100%">
  <br>
  <sub><b>Previs</b> mise en place, animée et filmée dans CozyClay · <b>AI video reference</b> une image en mosaïque légère sur quatre, un flou de mouvement entre les deux · <b>Prise Seedance 2.5</b> même caméra, mêmes coupes, une personne à la place d'un mannequin</sub>
</p>

- **AI video reference (zip).** La vidéo de référence, un `prompt.txt` avec le mouvement de caméra et les coupes de chaque plan, et la scène sous forme de données. L'agent qui a construit la scène écrit ce qui se passe dans chaque plan et à quel moment.
- **Écrit par un modèle, construit par un moteur.** Décrivez l'action. Un rédacteur de mouvement la planifie, un moteur déterministe produit chaque image et vérifie le glissement des pieds, les contacts et l'équilibre. Les courses suivent des coureurs capturés ; les sauts suivent la gravité.
- **Des figurines de cubes au rendu toon.** Les personnages sont des figurines de cubes, dessinées en aplats avec des traits noirs. Le Studio s'ouvre sur la scène avec l'agent à côté, et vous apportez votre propre ChatGPT, Claude ou clé API.
- **Tout s'annule.** Chaque modification, y compris chaque changement fait par l'agent, est une étape d'annulation.

Tout ce qui concerne 3.3 se trouve dans le [journal des modifications](CHANGELOG.md).

## Réalisez avec l'IA : votre agent construit la scène sous vos yeux

La même scène se pilote depuis trois endroits, en direct dans le viewport. Utilisez ChatGPT, Anthropic,
OpenAI, Gemini, MiniMax, OpenRouter ou CLIProxyAPI.

| Interface | Démarrer | Pour |
| --- | --- | --- |
| **Agent panel** | `Cmd/Ctrl+B` dans le studio | Discutez à côté du viewport et regardez chaque changement arriver. Connectez-vous avec ChatGPT ou utilisez votre propre clé ; le mouvement du corps passe par la même connexion. |
| **MCP server** | `npx -y cozyclay mcp` | Claude Desktop, Claude Code, Cursor ou tout client MCP. L'agent modifie la scène dans le studio que vous avez ouvert. |
| **Terminal** | `cclay live status --wait` | Des agents de code qui pilotent un studio en cours d'exécution depuis le shell, en JSON en entrée et en sortie. |

```json
{ "mcpServers": { "cozyclay": { "command": "npx", "args": ["-y", "cozyclay", "mcp"] } } }
```

## Démarrage rapide

```bash
npx cozyclay
```

C'est toute l'installation. Il vous faut Node.js 22.19 ou plus récent et un navigateur Chromium. Pas besoin
de GPU, de Python ni de téléchargement de modèle. Le studio s'ouvre sur `http://127.0.0.1:5180/app/`.

**Jamais utilisé de terminal ?** Téléchargez plutôt l'application. Le premier lancement télécharge CozyClay et peut prendre quelques minutes.

- [CozyClay pour macOS](https://github.com/HaD0Yun/cozyclay-releases/releases/latest/download/CozyClay.dmg) (Apple silicon et Intel, macOS 12 ou plus récent)
- [CozyClay pour Windows](https://github.com/HaD0Yun/CozyClay/releases/download/windows-installer/CozyClay-Setup.exe) (si Windows affiche « Windows a protégé votre ordinateur », choisissez Informations complémentaires, puis Exécuter quand même)

> **Vous demandez à un agent IA de l'installer ?** Donnez-lui le lien de ce dépôt. Ses instructions sont dans
> [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md).

<details>
<summary><b>Mise à jour</b></summary>

- Quand une version sort, le terminal affiche une ligne et le studio montre une puce **Update** dans la barre du haut (un clone des sources n'a que la ligne). Elles indiquent l'étape qui correspond à la façon dont vous avez installé et lancé CozyClay :

  | Installé avec | Étape |
  |---|---|
  | `npx cozyclay` | Quittez-le et lancez `npx cozyclay@latest` |
  | `npm install -g cozyclay` | **Update now** dans la puce, ou `npm install -g cozyclay@latest` |
  | `npm install cozyclay` dans un projet | `npm update cozyclay` dans ce projet |
  | l'installateur ou l'application de bureau | Fermez CozyClay et rouvrez-le |
  | le paquet du store | Mettez-le à jour dans le store |
  | un clone des sources | `git pull` |
  | autre chose | Relancez-le comme vous l'avez installé, avec `cozyclay@latest` |

- Après `npm install -g cozyclay`, **Update now** demande au registre la dernière version et l'installe. **Restart now** lance la nouvelle version dans le même terminal. Si CozyClay ne peut pas redémarrer depuis le studio, la puce le signale et donne la commande.
- Sous Windows, la puce affiche la commande à copier. La mise à jour en un clic y est désactivée volontairement.
- `cclay update` installe la dernière version globalement depuis le terminal.
- Désactivez la vérification pour un lancement avec `--no-update-check` ou `COZYCLAY_NO_UPDATE_CHECK=1`. Désactivez-la définitivement avec `cclay update --off`, et réactivez-la avec `cclay update --on`.

</details>

<details>
<summary><b>Depuis les sources</b></summary>

```bash
git clone https://github.com/HaD0Yun/CozyClay.git && cd CozyClay
npm install
npm run dev     # http://127.0.0.1:5180/app/
npm test
```

Les règles de contribution sont dans [`AGENTS.md`](AGENTS.md). Ouvrez les pull requests vers `main`. Les nouveaux contributeurs signent le [CLA](CLA.md) en commentant leur pull request.

</details>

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
| [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md) | Installer, lancer et connecter, écrit pour les agents IA |
| [`docs/agent-cli.md`](docs/agent-cli.md) | `cclay live`, fournisseurs de modèles, sessions |
| [`mcp/README.md`](mcp/README.md) | Outils MCP et protocole en direct |
| [`docs/studio-ui-ia.md`](docs/studio-ui-ia.md) | Chaque contrôle et son emplacement |
| [`docs/motion3-agent-guide.md`](docs/motion3-agent-guide.md) | L'ancien moteur de mouvement (MCP, `cclay live`, `COZYCLAY_MOTION_ENGINE=old`) : spécifications de mouvement, compilation et QA |
| [`docs/privacy.md`](docs/privacy.md) | Télémétrie anonyme et comment la désactiver (`cclay telemetry off`) |
| [`AGENTS.md`](AGENTS.md) | Règles de contribution |

## Skills pour agents

Ce dépôt fournit une marketplace de plugins indépendante de l'agent dans [`.agents/plugins/`](.agents/plugins/marketplace.json) : des skills pour la previs dans le navigateur (mise en place, poses, caméras, coupes) et pour piloter le MCP de CozyClay depuis un agent de code, plus un `.mcp.json` fourni qui lance `npx -y cozyclay mcp`.

Dans les agents qui prennent en charge `.agents/plugins`, ajoutez ce dépôt comme marketplace et installez-y le plugin `cozyclay`. Le même plugin se trouve dans [`plugins/cozyclay`](plugins/cozyclay) pour les hôtes qui lisent les manifestes Claude Code ou Codex (par exemple `/plugin install cozyclay --marketplace HaD0Yun/CozyClay`). Les notes détaillées d'installation et d'exécution pour n'importe quel agent restent dans [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md).

## Mettez en place votre premier plan

Gratuit, open source, et lancé dans votre navigateur en moins d'une minute : `npx cozyclay`.
Les questions et les prises vont sur le [Discord](https://discord.gg/HFmXEPnv95). Vous avez trouvé un bug ou voulez une fonctionnalité ?
[Ouvrez une issue](https://github.com/HaD0Yun/CozyClay/issues).

## Licence

AGPL-3.0-or-later. Voir [`LICENSE`](LICENSE), [`LICENSING.md`](LICENSING.md) et
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md). Créé par [Doyun](https://github.com/HaD0Yun) chez
[NomaDamas](https://github.com/NomaDamas).
