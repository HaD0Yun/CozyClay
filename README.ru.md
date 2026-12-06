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
  <a href="README.pt-BR.md">Português (BR)</a> ·
  <b>Русский</b>
</p>

<h1 align="center">Сначала разведите кадр в 3D, потом генерируйте</h1>

<p align="center">
  Бесплатный превиз с открытым исходным кодом. Опишите агенту сцену, поставьте камеру и монтажные склейки,<br>
  а затем экспортируйте референс, которому следует видеомодель ИИ.
</p>

<p align="center">
  <a href="#быстрый-старт"><b>Установить CozyClay</b></a> ·
  <a href="https://cozyclay.org">cozyclay.org</a> ·
  <a href="https://discord.gg/HFmXEPnv95">Discord</a> ·
  <a href="CHANGELOG.md">Список изменений</a>
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
  <a href="https://discord.gg/HFmXEPnv95"><img alt="Discord" src="https://img.shields.io/badge/discord-join-5865F2?logo=discord&logoColor=white"></a>
</p>

<p align="center">
  <a href="https://cozyclay.org"><img src="docs/images/readme-hero.gif" alt="Слева: ночная погоня, разведённая в CozyClay 3.3. Справа: дубль Seedance 2.5, снятый по ней." width="100%"></a>
  <br>
  <sub><b>Слева:</b> превиз в CozyClay 3.3. <b>Справа:</b> дубль Seedance 2.5, снятый по нему.</sub>
</p>

<table>
  <tr>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-stones.gif" alt="Камни через ручей: сверху превиз, снизу дубль Seedance 2.5" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-wheelbarrow.gif" alt="Тачка на рампе: сверху превиз, снизу дубль Seedance 2.5" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="docs/images/readme/scene-subway.gif" alt="Брейкданс в метро: сверху превиз, снизу дубль Seedance 2.5" width="100%"></a></td>
  </tr>
  <tr>
    <td align="center"><sub>Камни через ручей</sub></td>
    <td align="center"><sub>Тачка на рампе</sub></td>
    <td align="center"><sub>Брейкданс в метро</sub></td>
  </tr>
</table>

<p align="center"><sub>Сверху: превиз. Снизу: дубль. Полные ролики на <a href="https://cozyclay.org">cozyclay.org</a>.</sub></p>

## Зачем: текстовый промпт не вмещает целую сцену

ИИ-видео стоит денег за каждый дубль, и один промах означает платить снова.

Примите эти решения заранее, в 3D, где их дёшево менять. Тогда видеомодель получает кадр
как референсное видео и промпт, прочитанный из сцены. Она следует вашей разводке, а не гадает.

| Чего не скажешь промптом | Где это задаётся |
| --- | --- |
| Кто где стоит | **Stage** |
| Как они двигаются | **Move** |
| Где стоит камера | **Shoot** |
| Когда склейка | **Shoot** |

## Как это работает: Stage, Move, Shoot, Export

Одна сцена от начала до конца, в том порядке, в каком работает съёмочная группа: построить место, разыграть
действие, поставить на него камеру и передать всё видеомодели.

<table>
  <tr>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-stage.gif" alt="Stage: городская площадь, построенная агентом" width="100%"><br>
      <b>1. Stage</b><br>
      Постройте место и соберите актёров. Скажите агенту, что там есть, или расставьте блоки сами: здания, реквизит, свет и актёров-кубических фигурок.
    </td>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-move.gif" alt="Move: курьер передаёт посылку пекарю" width="100%"><br>
      <b>2. Move</b><br>
      Скажите одним предложением, что происходит. Агент превращает это в движение, проверяет, что ноги стоят на месте, а руки держат то, что держат, и кладёт результат на таймлайн. Реквизит движется вместе с актёрами.
    </td>
    <td width="33%" valign="top">
      <img src="docs/images/readme/step-shoot.gif" alt="Shoot: три кадра на одном таймлайне" width="100%"><br>
      <b>3. Shoot</b><br>
      Решите, что увидит зритель. Добавьте кадры на таймлайн, проложите рельс для камеры или пустите её за актёром и посмотрите в объектив, чтобы выстроить каждый кадр.
    </td>
  </tr>
</table>

**4. Export.** Передайте кадр видеомодели. **File › Export** даёт три файла. Удерживайте Alt
(⌥ Option на Mac), чтобы получить пакет ключевых кадров, кадры глубины и нормалей, лист раскадровки и монтажный лист OTIO.

| Экспорт | Что вы получаете |
| --- | --- |
| **AI video reference** | Референсное видео с мозаикой и размытием и промпт с действием каждого кадра, в одном zip |
| **Depth** | Весь таймлайн как видео глубины, включая дым и стекло |
| **Video** | Весь таймлайн в mp4 |

## Новое в 3.3: ваша камера и склейки, естественное движение человека

Видеомодель копирует всё, что показывает референс, включая скованные позы кубических фигурок. Экспорт
AI video reference скрывает фигуру и сохраняет камеру, склейки и разводку, поэтому модель играет
сцену в своём естественном движении.

<p align="center">
  <img src="docs/images/readme/ref-3way.gif" alt="Превиз, AI video reference и дубль Seedance 2.5 одного и того же кадра" width="100%">
  <br>
  <sub><b>Превиз</b> поставлен, оживлён и снят в CozyClay · <b>AI video reference</b> лёгкая мозаика на каждом четвёртом кадре, между ними подвижное размытие · <b>Дубль Seedance 2.5</b> та же камера, те же склейки, человек вместо манекена</sub>
</p>

- **AI video reference (zip).** Референсное видео, `prompt.txt` с движением камеры и склейками каждого кадра и сцена в виде данных. Агент, построивший сцену, пишет, что и когда происходит в каждом кадре.
- **Пишет модель, строит движок.** Опишите действие. Автор движения планирует его, детерминированный движок создаёт каждый кадр и проверяет проскальзывание ног, контакты и равновесие. Бег повторяет записанных бегунов, прыжки подчиняются гравитации.
- **Кубические фигурки в мультяшном стиле.** Персонажи — кубические фигурки, нарисованные плоско с чёрным контуром. Студия открывается на сцене с агентом рядом, а вы подключаете свой ChatGPT, Claude или API-ключ.
- **Отмена чего угодно.** Каждая правка, включая каждое изменение агента, — это один шаг отмены.

Всё, что вошло в 3.3, есть в [списке изменений](CHANGELOG.md).

## Режиссируйте с ИИ: агент строит сцену у вас на глазах

Одной и той же сценой можно управлять из трёх мест, вживую во вьюпорте. Подключайте ChatGPT, Anthropic,
OpenAI, Gemini, MiniMax, OpenRouter или CLIProxyAPI.

| Способ | Запуск | Для чего |
| --- | --- | --- |
| **Agent panel** | `Cmd/Ctrl+B` в студии | Чат рядом с вьюпортом, где видно, как применяется каждое изменение. Войдите через ChatGPT или используйте свой ключ; движение тела работает через тот же вход. |
| **MCP server** | `npx -y cozyclay mcp` | Claude Desktop, Claude Code, Cursor или любой MCP-клиент. Агент редактирует сцену в открытой у вас студии. |
| **Terminal** | `cclay live status --wait` | Агенты для кода, управляющие запущенной студией из командной строки, на входе и выходе JSON. |

```json
{ "mcpServers": { "cozyclay": { "command": "npx", "args": ["-y", "cozyclay", "mcp"] } } }
```

## Быстрый старт

```bash
npx cozyclay
```

Это вся установка. Нужны Node.js 22.19 или новее и браузер на Chromium. Не нужны
GPU, Python и загрузка моделей. Студия открывается по адресу `http://127.0.0.1:5180/app/`.

**Никогда не пользовались терминалом?** Скачайте приложение. При первом запуске оно загружает CozyClay, это может занять несколько минут.

- [CozyClay для macOS](https://github.com/HaD0Yun/cozyclay-releases/releases/latest/download/CozyClay.dmg) (Apple silicon и Intel, macOS 12 или новее)
- [CozyClay для Windows](https://github.com/HaD0Yun/CozyClay/releases/download/windows-installer/CozyClay-Setup.exe) (если Windows показывает «Система Windows защитила ваш компьютер», выберите «Подробнее», затем «Выполнить в любом случае»)

> **Хотите, чтобы установкой занялся ИИ-агент?** Дайте ему ссылку на этот репозиторий. Инструкции для него лежат в
> [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md).

<details>
<summary><b>Обновление</b></summary>

- Когда выходит релиз, терминал печатает одну строку, а в верхней панели студии появляется чип **Update** (клон исходников получает только строку). Они называют шаг, подходящий к тому, как вы установили и запустили CozyClay:

  | Как установлено | Шаг |
  |---|---|
  | `npx cozyclay` | Закройте его и запустите `npx cozyclay@latest` |
  | `npm install -g cozyclay` | **Update now** в чипе или `npm install -g cozyclay@latest` |
  | `npm install cozyclay` в проекте | `npm update cozyclay` в этом проекте |
  | установщик или десктопное приложение | Закройте CozyClay и откройте снова |
  | пакет из магазина | Обновите в магазине |
  | клон исходников | `git pull` |
  | что-то другое | Запустите заново тем же способом, что при установке, с `cozyclay@latest` |

- После `npm install -g cozyclay` кнопка **Update now** запрашивает у реестра новейший релиз и устанавливает его. **Restart now** запускает новую версию в том же терминале. Если CozyClay не может перезапуститься из студии, чип сообщает об этом и называет команду.
- В Windows чип вместо этого показывает команду для копирования. Обновление в один клик там отключено намеренно.
- `cclay update` устанавливает новейший релиз глобально из терминала.
- Отключить проверку на один запуск можно через `--no-update-check` или `COZYCLAY_NO_UPDATE_CHECK=1`. Отключить насовсем — `cclay update --off`, включить обратно — `cclay update --on`.

</details>

<details>
<summary><b>Из исходников</b></summary>

```bash
git clone https://github.com/HaD0Yun/CozyClay.git && cd CozyClay
npm install
npm run dev     # http://127.0.0.1:5180/app/
npm test
```

Правила участия описаны в [`AGENTS.md`](AGENTS.md). Открывайте пул-реквесты в `main`. Новые участники подписывают [CLA](CLA.md) комментарием в своём пул-реквесте.

</details>

## Руководства

| Читать | О чём |
| --- | --- |
| [Greybox to AI video](https://cozyclay.org/greybox-to-video/) | Почему серая болванка — самый надёжный вход для видеомодели, и цикл «сначала развести, потом генерировать» |
| [Seedance 2.5 camera control](https://cozyclay.org/seedance-camera-control/) | Как получать одну и ту же камеру в каждом дубле с помощью референсного клипа |
| [Previs software compared](https://cozyclay.org/previs-software/) | Сравнение бесплатных, открытых и браузерных инструментов превиза |
| [Camera control for AI video](https://cozyclay.org/ai-camera-control/) | Почему промпты камеры «плывут» и что модели принимают на самом деле |

## Документация

| Читать | О чём |
| --- | --- |
| [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md) | Установка, запуск и подключение, написано для ИИ-агентов |
| [`docs/agent-cli.md`](docs/agent-cli.md) | `cclay live`, провайдеры моделей, сессии |
| [`mcp/README.md`](mcp/README.md) | Инструменты MCP и live-протокол |
| [`docs/studio-ui-ia.md`](docs/studio-ui-ia.md) | Каждый элемент управления и где он находится |
| [`docs/motion3-agent-guide.md`](docs/motion3-agent-guide.md) | Старый движок движения (MCP, `cclay live`, `COZYCLAY_MOTION_ENGINE=old`): спецификации движения, компиляция и QA |
| [`docs/privacy.md`](docs/privacy.md) | Анонимная телеметрия и как её отключить (`cclay telemetry off`) |
| [`AGENTS.md`](AGENTS.md) | Правила участия |

## Скиллы для агентов

В этом репозитории есть независимый от агента маркетплейс плагинов в [`.agents/plugins/`](.agents/plugins/marketplace.json): скиллы для превиза в браузере (разводка, позы, камеры, склейки) и для управления MCP CozyClay из агента для кода, а также готовый `.mcp.json`, который запускает `npx -y cozyclay mcp`.

В агентах с поддержкой `.agents/plugins` добавьте этот репозиторий как маркетплейс и установите из него плагин `cozyclay`. Тот же плагин лежит в [`plugins/cozyclay`](plugins/cozyclay) для хостов, читающих манифесты Claude Code или Codex (например, `/plugin install cozyclay --marketplace HaD0Yun/CozyClay`). Подробные заметки по установке и запуску для любого агента по-прежнему в [`INSTALL_FOR_AGENTS.md`](INSTALL_FOR_AGENTS.md).

## Разведите свой первый кадр

Бесплатно, с открытым кодом и в вашем браузере меньше чем за минуту: `npx cozyclay`.
Вопросы и дубли — в [Discord](https://discord.gg/HFmXEPnv95). Нашли ошибку или хотите новую функцию?
[Откройте issue](https://github.com/HaD0Yun/CozyClay/issues).

## Лицензия

AGPL-3.0-or-later. См. [`LICENSE`](LICENSE), [`LICENSING.md`](LICENSING.md) и
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md). Сделано [Doyun](https://github.com/HaD0Yun) в
[NomaDamas](https://github.com/NomaDamas).
