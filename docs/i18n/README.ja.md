<p align="center">
  <img src="../../docs/images/cozyclay-banner-readme.jpg" alt="CozyClay" width="100%">
</p>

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

<h1 align="center">ショットを3Dで組んでから、生成する</h1>

<p align="center">
  無料のオープンソース・プリビズ。エージェントにシーンを伝え、カメラとカットを決めたら、<br>
  AI動画モデルがそのまま従うリファレンスを書き出します。
</p>

<p align="center">
  <a href="#クイックスタート"><b>CozyClayをインストール</b></a> ·
  <a href="https://cozyclay.org">cozyclay.org</a> ·
  <a href="https://discord.gg/CDKmnABgMk">Discord</a> ·
  <a href="../../CHANGELOG.md">変更履歴</a>
</p>

> **このリポジトリはオープンソースの 3D Studio です** (ブラウザでブロッキング、ポーズ、カメラ、カット).
> **CozyClay Desktop** (キャンバス、エージェント、AI 動画アカウントを使う Mac アプリ) は別製品で、このリポジトリでは開発していません。
> Desktop の質問、不具合、Early Access: **[Discord へどうぞ](https://discord.gg/CDKmnABgMk)**.

<p align="center">
  <a href="../../LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
</p>

<p align="center">
  <a href="https://cozyclay.org"><img src="../../docs/images/readme-hero.gif" alt="左：CozyClay 3.3で組んだ夜の追跡シーン。右：それをもとに作ったSeedance 2.5のテイク。" width="100%"></a>
  <br>
  <sub><b>左：</b>CozyClay 3.3のプリビズ。<b>右：</b>それをもとに作ったSeedance 2.5のテイク。</sub>
</p>

<table>
  <tr>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-stones.gif" alt="飛び石：上がプリビズ、下がSeedance 2.5のテイク" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-wheelbarrow.gif" alt="手押し車とスロープ：上がプリビズ、下がSeedance 2.5のテイク" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-subway.gif" alt="地下鉄のブレイクダンス：上がプリビズ、下がSeedance 2.5のテイク" width="100%"></a></td>
  </tr>
  <tr>
    <td align="center"><sub>飛び石</sub></td>
    <td align="center"><sub>手押し車とスロープ</sub></td>
    <td align="center"><sub>地下鉄のブレイクダンス</sub></td>
  </tr>
</table>

<p align="center"><sub>上：プリビズ。下：テイク。全編は<a href="https://cozyclay.org">cozyclay.org</a>で。</sub></p>

## クイックスタート

Node.js 22.19 以降と Chromium 系ブラウザーが必要です。次のコマンドでエディターを開きます。

```sh
npx cozyclay
```

コーディングエージェントにシーンを作らせて見守るには、プラグインを追加します。

```sh
# Claude Code
claude plugin marketplace add HaD0Yun/CozyClay
claude plugin install cozyclay@cozyclay

# Codex
codex plugin marketplace add HaD0Yun/CozyClay
codex plugin add cozyclay@cozyclay
```

Three.js のファイルひとつでシーンを作り、保存するたびにエディターで確認できます。カメラレールとカットを調整し、全編を動画または深度映像として書き出せます。

Node.js 22.19 以降を使い、リポジトリのルートで次のコマンドを実行します。

```sh
npm ci
npm run dev
```

<http://127.0.0.1:5180/scene/> を開きます。`scene/content.js` には信頼できるコードだけを使用してください。外部エージェントを接続するには別のターミナルで次のコマンドを実行し、出力された設定をクライアントに追加します。

```sh
node bin/scene/cli.mjs config --port 5180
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

## エージェントスキル

プラグインはプロジェクトのフォルダーで `npx cozyclay mcp` を実行し、シーンを保存するまでポートを開きません。 [`plugins/cozyclay`](../../plugins/cozyclay) · [`.agents/plugins`](../../.agents/plugins/marketplace.json) · [`INSTALL_FOR_AGENTS.md`](../../INSTALL_FOR_AGENTS.md)

## License

AGPL-3.0-or-later。[`LICENSE`](../../LICENSE)、[`LICENSING.md`](../../LICENSING.md)、
[`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md) を参照してください。[Doyun Ha](https://github.com/HaD0Yun) が作っています。
