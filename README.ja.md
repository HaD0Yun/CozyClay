<p align="center">
  <img src="docs/images/cozyclay-banner-readme.jpg" alt="CozyClay" width="100%">
</p>

<p align="center">
  <a href="README.md">English</a> ·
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
  <a href="https://discord.gg/HFmXEPnv95">Discord</a> ·
  <a href="CHANGELOG.md">変更履歴</a>
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
  <a href="https://discord.gg/HFmXEPnv95"><img alt="Discord" src="https://img.shields.io/badge/discord-join-5865F2?logo=discord&logoColor=white"></a>
</p>

<p align="center">
  <a href="https://cozyclay.org"><img src="docs/images/readme-hero.gif" alt="左：CozyClay 3.3で組んだ夜の追跡シーン。右：それをもとに作ったSeedance 2.5のテイク。" width="100%"></a>
  <br>
  <sub><b>左：</b>CozyClay 3.3のプリビズ。<b>右：</b>それをもとに作ったSeedance 2.5のテイク。</sub>
</p>

<table>
  <tr>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-stones.gif" alt="飛び石：上がプリビズ、下がSeedance 2.5のテイク" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-wheelbarrow.gif" alt="手押し車とスロープ：上がプリビズ、下がSeedance 2.5のテイク" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-subway.gif" alt="地下鉄のブレイクダンス：上がプリビズ、下がSeedance 2.5のテイク" width="100%"></a></td>
  </tr>
  <tr>
    <td align="center"><sub>飛び石</sub></td>
    <td align="center"><sub>手押し車とスロープ</sub></td>
    <td align="center"><sub>地下鉄のブレイクダンス</sub></td>
  </tr>
</table>

<p align="center"><sub>上：プリビズ。下：テイク。全編は<a href="https://cozyclay.org">cozyclay.org</a>で。</sub></p>

## なぜ：テキストプロンプトではシーン全体を伝えきれない

AI動画は1テイクごとにお金がかかり、一度外せばまた払うことになります。

だから先に3Dで決めておきます。3Dなら変更は安く済みます。動画モデルにはショットがリファレンス動画と、
シーンから読み取ったプロンプトとして渡ります。モデルは推測ではなく、あなたのブロッキングに従います。

| プロンプトでは伝えられないこと | 決める場所 |
| --- | --- |
| 誰がどこに立つか | **Stage** |
| どう動くか | **Move** |
| カメラがどこにあるか | **Shoot** |
| いつカットするか | **Shoot** |

## 仕組み：Stage、Move、Shoot、Export

ひとつのシーンを最初から最後まで、撮影チームと同じ順番で進めます。場所を作り、演技をつけ、
カメラを置き、動画モデルに渡します。

<table>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-stage.gif" alt="Stage：エージェントが作った町の広場" width="100%"><br>
      <b>1. Stage</b><br>
      場所とキャストを作ります。何があるかをエージェントに伝えるか、自分でブロックを置きます。建物、小道具、ライト、キューブ人形の役者。
    </td>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-move.gif" alt="Move：配達員がパン屋に小包を渡す" width="100%"><br>
      <b>2. Move</b><br>
      何が起きるかを一文で伝えます。エージェントがそれを動きに変え、足が地面に着いたままか、手が持ち物から離れていないかを確かめてタイムラインに置きます。小道具も役者と一緒に動きます。
    </td>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-shoot.gif" alt="Shoot：1本のタイムラインに3つのショット" width="100%"><br>
      <b>3. Shoot</b><br>
      観客に何を見せるかを決めます。タイムラインにショットを足し、カメラが走るレールを敷くか役者を追わせ、レンズ越しに覗いて一つずつフレーミングします。
    </td>
  </tr>
</table>

**4. Export.** ショットを動画モデルに渡します。**File › Export** で3種類のファイルを書き出せます。Alt
（Macでは⌥ Option）を押しながら選ぶと、キーフレームパック、深度・法線の静止画、ストーリーボードシート、OTIOカットリストも出せます。

| Export | 得られるもの |
| --- | --- |
| **AI video reference** | モザイクとブラーをかけたリファレンス動画と、各ショットのアクションを書いたプロンプトをひとつのzipに |
| **Depth** | タイムライン全体を深度動画に。煙もガラスも含めて |
| **Video** | タイムライン全体をmp4に |

## 3.3の新機能：カメラとカットはあなたのもの、動きは人間のもの

動画モデルはリファレンスに映るものを何でも真似します。キューブ人形のぎこちないポーズまで。AI video
reference の書き出しは人形を隠し、カメラ、カット、ブロッキングだけを残すので、モデルは自分の自然な動きでシーンを演じます。

<p align="center">
  <img src="docs/images/readme/ref-3way.gif" alt="同じショットのプリビズ、AI video reference、Seedance 2.5のテイク" width="100%">
  <br>
  <sub><b>プリビズ</b> CozyClayでStage、Move、Shootしたもの · <b>AI video reference</b> 4フレームに1枚の軽いモザイク、その間は動くブラー · <b>Seedance 2.5のテイク</b> 同じカメラ、同じカット、マネキンの代わりに人</sub>
</p>

- **AI video reference（zip）。** リファレンス動画、各ショットのカメラの動きとカットを書いた `prompt.txt`、そしてデータとしてのシーン。シーンを作ったエージェントが、各ショットで何がいつ起きるかを書きます。
- **モデルが書き、エンジンが作る。** アクションを言葉で伝えます。モーションライターが計画を立て、決定的エンジンが全フレームを作りながら足の滑り、接触、バランスを確かめます。走りはキャプチャした走者の動きに従い、ジャンプは重力に従います。
- **トゥーン調のキューブ人形。** キャラクターはキューブ人形で、黒い線のフラットな絵で描かれます。Studioはステージの横にエージェントがいる状態で開き、自分のChatGPT、Claude、またはAPIキーを使えます。
- **何でも元に戻せる。** エージェントによる変更を含め、すべての編集が1回のアンドゥで戻せます。

3.3の変更はすべて[変更履歴](CHANGELOG.md)にあります。

## AIで演出する：見ている前でエージェントがシーンを作る

同じシーンを3つの場所から、ビューポートを見ながらリアルタイムで操作できます。ChatGPT、Anthropic、
OpenAI、Gemini、MiniMax、OpenRouter、CLIProxyAPIが使えます。

| 方式 | 起動 | 用途 |
| --- | --- | --- |
| **Agent panel** | Studioで `Cmd/Ctrl+B` | ビューポートの横でチャットし、変更が反映されるのを見られます。ChatGPTでサインインするか、自分のキーを使います。体の動きも同じサインインで動きます。 |
| **MCP server** | `npx -y cozyclay mcp` | Claude Desktop、Claude Code、Cursorなど、あらゆるMCPクライアント。開いているStudioのシーンをエージェントが編集します。 |
| **Terminal** | `cclay live status --wait` | シェルから起動中のStudioを操作するコーディングエージェント向け。入出力はJSON。 |

```json
{ "mcpServers": { "cozyclay": { "command": "npx", "args": ["-y", "cozyclay", "mcp"] } } }
```

## クイックスタート

```bash
npx cozyclay
```

インストールはこれだけです。Node.js 22.19以降とChromium系ブラウザが必要です。GPU、Python、
モデルのダウンロードは不要です。Studioは `http://127.0.0.1:5180/app/` で開きます。

**ターミナルを使ったことがない？** アプリをダウンロードしてください。初回起動時にCozyClayをダウンロードするため、数分かかることがあります。

- [CozyClay for macOS](https://github.com/HaD0Yun/cozyclay-releases/releases/latest/download/CozyClay.dmg)（Apple siliconとIntel、macOS 12以降）
- [CozyClay for Windows](https://github.com/HaD0Yun/CozyClay/releases/download/windows-installer/CozyClay-Setup.exe)（「WindowsによってPCが保護されました」と表示されたら、「詳細情報」→「実行」を選んでください）

> **AIエージェントにセットアップを任せますか？** このリポジトリのリンクを渡してください。手順は
> [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md) にあります。

<details>
<summary><b>アップデート</b></summary>

- 新しいリリースが出ると、ターミナルに1行表示され、Studioの上部バーに **Update** チップが出ます（ソースからクローンした場合は1行の表示だけ）。どちらも、CozyClayをインストール・起動した方法に合った手順を示します。

  | インストール方法 | 手順 |
  |---|---|
  | `npx cozyclay` | 終了して `npx cozyclay@latest` を実行 |
  | `npm install -g cozyclay` | チップの **Update now**、または `npm install -g cozyclay@latest` |
  | プロジェクト内で `npm install cozyclay` | そのプロジェクトで `npm update cozyclay` |
  | インストーラーまたはデスクトップアプリ | CozyClayを閉じて開き直す |
  | ストア版パッケージ | ストアでアップデート |
  | ソースのクローン | `git pull` |
  | それ以外 | インストールしたときと同じ方法で、`cozyclay@latest` を使って起動し直す |

- `npm install -g cozyclay` の後なら、**Update now** がレジストリに最新リリースを問い合わせてインストールします。**Restart now** は同じターミナルで新しいバージョンを起動します。Studioから再起動できない場合は、チップがそう伝え、実行するコマンドを示します。
- Windowsではチップがコピー用のコマンドを表示します。ワンクリック更新は意図的に無効にしています。
- `cclay update` はターミナルから最新リリースをグローバルにインストールします。
- 1回の起動だけ確認を止めるには `--no-update-check` または `COZYCLAY_NO_UPDATE_CHECK=1`。ずっと止めるには `cclay update --off`、戻すには `cclay update --on` です。

</details>

<details>
<summary><b>ソースから</b></summary>

```bash
git clone https://github.com/HaD0Yun/CozyClay.git && cd CozyClay
npm install
npm run dev     # http://127.0.0.1:5180/app/
npm test
```

コントリビューションのルールは [`AGENTS.md`](AGENTS.md) にあります。プルリクエストは `main` に向けて作成してください。初めてのコントリビューターは、プルリクエストにコメントして [CLA](CLA.md) に署名してください。

</details>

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
| [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md) | AIエージェント向けに書いたインストール・実行・接続の手順 |
| [`docs/agent-cli.md`](docs/agent-cli.md) | `cclay live`、モデルプロバイダー、セッション |
| [`mcp/README.md`](mcp/README.md) | MCPツールとライブプロトコル |
| [`docs/studio-ui-ia.md`](docs/studio-ui-ia.md) | すべてのコントロールとその場所 |
| [`docs/motion3-agent-guide.md`](docs/motion3-agent-guide.md) | 旧モーションエンジン（MCP、`cclay live`、`COZYCLAY_MOTION_ENGINE=old`）：モーションスペック、コンパイル、QA |
| [`docs/privacy.md`](docs/privacy.md) | 匿名テレメトリとその無効化（`cclay telemetry off`） |
| [`AGENTS.md`](AGENTS.md) | コントリビューションのルール |

## エージェントスキル

このリポジトリは [`.agents/plugins/`](.agents/plugins/marketplace.json) にエージェント非依存のプラグインマーケットプレイスを同梱しています。ブラウザでのプリビズ（ブロッキング、ポーズ、カメラ、カット）と、コーディングエージェントからCozyClay MCPを操作するためのスキルに加え、`npx -y cozyclay mcp` を実行する `.mcp.json` も入っています。

`.agents/plugins` に対応したエージェントでは、このリポジトリをマーケットプレイスとして追加し、そこから `cozyclay` プラグインをインストールしてください。Claude CodeやCodexのマニフェストを読むホスト向けには、同じプラグインが [`plugins/cozyclay`](plugins/cozyclay) にあります（例：`/plugin install cozyclay --marketplace HaD0Yun/CozyClay`）。どのエージェントでも使える詳しいインストール・実行の手順は、引き続き [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md) にあります。

## 最初のショットを組もう

無料、オープンソース、1分もかからずブラウザで動きます：`npx cozyclay`。
質問やテイクは[Discord](https://discord.gg/HFmXEPnv95)へ。バグを見つけた、または欲しい機能がありますか？
[Issueを開いてください](https://github.com/HaD0Yun/CozyClay/issues)。

## License

AGPL-3.0-or-later。[`LICENSE`](LICENSE)、[`LICENSING.md`](LICENSING.md)、
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) を参照してください。[NomaDamas](https://github.com/NomaDamas) の
[Doyun](https://github.com/HaD0Yun) が作っています。
