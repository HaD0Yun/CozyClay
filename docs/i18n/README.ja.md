<p align="center">
  <a href="../../README.md">English</a> ·
  <a href="README.ko.md">한국어</a> ·
  <b>日本語</b> ·
  <a href="README.zh-CN.md">简体中文</a> ·
  <a href="README.zh-TW.md">繁體中文</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.pt-BR.md">Português (BR)</a> ·
  <a href="README.ru.md">Русский</a>
</p>

<h1 align="center">CozyClay</h1>

<h3 align="center">コーディングエージェントのための3D環境</h3>

<p align="center">
  <b>MCPサーバーを内蔵したThree.jsエディターです。</b><br>
  Claude CodeやCodexにシーンを伝えると、1つのThree.jsファイルとして書かれ、その様子が画面に現れます。<br>
  手で物を動かし、カメラとカットを決め、動画に書き出せます。無料のオープンソースです。
</p>

<p align="center">
  <a href="#クイックスタート"><b>CozyClayをインストール</b></a> ·
  <a href="https://cozyclay.org">cozyclay.org</a> ·
  <a href="https://discord.gg/CDKmnABgMk">Discord</a> ·
  <a href="../../CHANGELOG.md">変更履歴</a>
</p>

<p align="center">
  <a href="../../LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
</p>

<p align="center">
  <img src="../../docs/images/readme/agent-builds.webp" alt="コーディングエージェントが、嵐の中の灯台を保存のたびに少しずつ作っていきます。" width="100%">
  <br>
  <sub>コーディングエージェントが、嵐の中の灯台を保存のたびに少しずつ作っていきます。</sub>
</p>

> **このリポジトリはオープンソースの 3D Studio です** (ブラウザでブロッキング、ポーズ、カメラ、カット).
> **CozyClay Desktop** (キャンバス、エージェント、AI 動画アカウントを使う Mac アプリ) は別製品で、このリポジトリでは開発していません。
> Desktop の質問、不具合、Early Access: **[Discord へどうぞ](https://discord.gg/CDKmnABgMk)**.

## 使い方

1. **エージェントにシーンを伝える。** Claude Code、CodexなどのMCPクライアントが、シーンを1つのThree.jsファイルとして書きます。保存のたびに、開いているエディターに反映されます。MCPまたはCLIから、ショットの設定、物の移動、書き出しもできます。
2. **自分の手で直す。** 物を動かし、ポーズを付け、カメラの経路を描き、カットを決めます。手で直した内容はファイルの横に保存され、エージェントがコードを書き直しても残ります。
3. **リファレンスを書き出す。** タイムライン全体を動画、深度、ブラー＋モザイク(mp4)で書き出し、Seedanceなどの動画モデルに渡します。

<p align="center">
  <img src="../../docs/images/readme/hand-edit.webp" alt="ボートを手で動かした後にエージェントがコードを書き直しても、ボートは置いた場所に残ります。" width="100%">
  <br>
  <sub>ボートを手で動かした後にエージェントがコードを書き直しても、ボートは置いた場所に残ります。</sub>
</p>

<p align="center">
  <img src="../../docs/images/readme/agent-scenes.webp" alt="コーディングエージェントがCozyClay 4.0で作ったシーン。どれもThree.jsファイル1つです。" width="100%">
  <br>
  <sub>コーディングエージェントがCozyClay 4.0で作ったシーン。どれもThree.jsファイル1つです。</sub>
</p>

## クイックスタート

<!-- 4.0 release: remove this note and put npm first (docs/releasing.md) -->
> **4.0はまだnpmにありません。** このページは4.0の説明です。リリースまでは`npx cozyclay`で3.3.10が入り、下のプラグインは起動しません。今4.0を使うにはソースから実行してください。

Node.js 22.19以上とChromium系ブラウザが必要です。

### ソースから実行

```sh
git clone https://github.com/HaD0Yun/CozyClay.git
cd CozyClay
npm ci
npm run build:scene
node bin/cozyclay.mjs
```

サンプルシーンが開きます。自分のシーンを作るには、プロジェクトのフォルダーでエージェントを接続します。

```sh
# Claude Code
claude mcp add cozyclay -- node /path/to/CozyClay/bin/cozyclay.mjs mcp

# Codex
codex mcp add cozyclay -- node /path/to/CozyClay/bin/cozyclay.mjs mcp
```

続けてシーンを頼みます。

```text
嵐の中の灯台を3カットのシーンにして、エディターのリンクを教えて。
```

シーンのコードはブラウザで実行されます。信頼できるファイルだけを開いてください。

### npmから(4.0リリース後)

```sh
npx cozyclay
```

今いるフォルダーの`scene/content.js`を開き、なければサンプルを開きます。プラグインを追加すると、エージェントがシーンを作る様子を見られます。

```sh
# Claude Code
claude plugin marketplace add HaD0Yun/CozyClay
claude plugin install cozyclay@cozyclay

# Codex
codex plugin marketplace add HaD0Yun/CozyClay
codex plugin add cozyclay@cozyclay
```

配布版の機能はこのブランチと異なる場合があります。 [macOS](https://github.com/HaD0Yun/cozyclay-releases/releases/latest/download/CozyClay.dmg) · [Windows](https://github.com/HaD0Yun/CozyClay/releases/download/windows-installer/CozyClay-Setup.exe) · [npm](https://www.npmjs.com/package/cozyclay)

## ガイド

| 読む | 内容 |
| --- | --- |
| [Greybox to AI video](https://cozyclay.org/greybox-to-video/) | グレーのブロックアウトが動画モデルにとって最も信頼できる入力である理由と、組んでから生成するループ |
| [Seedance 2.5 camera control](https://cozyclay.org/seedance-camera-control/) | リファレンスクリップで毎テイク同じカメラを得る方法 |
| [Previs software compared](https://cozyclay.org/previs-software/) | 無料・オープンソース・ブラウザ型のプリビズツールを並べて比較 |
| [Camera control for AI video](https://cozyclay.org/ai-camera-control/) | カメラプロンプトがぶれる理由と、モデルが実際に受け付けるもの |

## ドキュメント

| 読む | 内容 |
| --- | --- |
| [`INSTALL_FOR_AGENTS.md`](../../INSTALL_FOR_AGENTS.md) | AIエージェント向けに書いたインストール・実行・接続の手順 |
| [`docs/agent-cli.md`](../agent-cli.md) | `cclay scene` |
| [`mcp/README.md`](../../mcp/README.md) | MCPツールとライブプロトコル |
| [`scene/README.md`](../../scene/README.md) | `cclay-scene` |
| [`docs/privacy.md`](../privacy.md) | 匿名テレメトリとその無効化（`cclay telemetry off`） |

コントリビューションのルールは [`AGENTS.md`](../../AGENTS.md) にあります。プルリクエストは `main` に向けて作成してください。初めてのコントリビューターは、プルリクエストにコメントして [CLA](../../CLA.md) に署名してください。

## License

AGPL-3.0-or-later。[`LICENSE`](../../LICENSE)、[`LICENSING.md`](../../LICENSING.md)、
[`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md) を参照してください。[Doyun Ha](https://github.com/HaD0Yun) が作っています。
