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
  <a href="https://discord.gg/CDKmnABgMk">Discord</a> ·
  <a href="../../CHANGELOG.md">Список изменений</a>
</p>

> **Этот репозиторий — открытая 3D Studio** (блокинг, позы, камера и склейки в браузере).
> **CozyClay Desktop** (приложение для Mac с холстом, агентом и аккаунтами ИИ-видео) — отдельный продукт, здесь он не разрабатывается.
> Вопросы, ошибки и Early Access по Desktop: **[заходите в Discord](https://discord.gg/CDKmnABgMk)**.

<p align="center">
  <a href="../../LICENSE"><img alt="License: AGPL-3.0" src="https://img.shields.io/badge/license-AGPL--3.0-blue"></a>
  <a href="https://www.npmjs.com/package/cozyclay"><img alt="npm" src="https://img.shields.io/npm/v/cozyclay"></a>
  <img alt="Node 22.19+" src="https://img.shields.io/badge/node-22.19%2B-brightgreen">
  <a href="https://github.com/HaD0Yun/CozyClay/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/HaD0Yun/CozyClay?style=flat"></a>
</p>

<p align="center">
  <a href="https://cozyclay.org"><img src="../../docs/images/readme-hero.gif" alt="Слева: ночная погоня, разведённая в CozyClay 3.3. Справа: дубль Seedance 2.5, снятый по ней." width="100%"></a>
  <br>
  <sub><b>Слева:</b> превиз в CozyClay 3.3. <b>Справа:</b> дубль Seedance 2.5, снятый по нему.</sub>
</p>

<table>
  <tr>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-stones.gif" alt="Камни через ручей: сверху превиз, снизу дубль Seedance 2.5" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-wheelbarrow.gif" alt="Тачка на рампе: сверху превиз, снизу дубль Seedance 2.5" width="100%"></a></td>
    <td width="33%"><a href="https://cozyclay.org"><img src="../../docs/images/readme/scene-subway.gif" alt="Брейкданс в метро: сверху превиз, снизу дубль Seedance 2.5" width="100%"></a></td>
  </tr>
  <tr>
    <td align="center"><sub>Камни через ручей</sub></td>
    <td align="center"><sub>Тачка на рампе</sub></td>
    <td align="center"><sub>Брейкданс в метро</sub></td>
  </tr>
</table>

<p align="center"><sub>Сверху: превиз. Снизу: дубль. Полные ролики на <a href="https://cozyclay.org">cozyclay.org</a>.</sub></p>

## Быстрый старт

Нужны Node.js 22.19 или новее и браузер на Chromium. Эта команда открывает редактор.

```sh
npx cozyclay
```

Чтобы агент строил сцену у вас на глазах, добавьте плагин.

```sh
# Claude Code
claude plugin marketplace add HaD0Yun/CozyClay
claude plugin install cozyclay@cozyclay

# Codex
codex plugin marketplace add HaD0Yun/CozyClay
codex plugin add cozyclay@cozyclay
```

Создайте сцену в одном файле Three.js и проверяйте результат после каждого сохранения. Настройте траектории камеры и монтажные склейки и экспортируйте всю последовательность как обычное видео или видео глубины.

Выполните эти команды из корня репозитория с Node.js 22.19 или новее.

```sh
npm ci
npm run dev
```

Откройте <http://127.0.0.1:5180/scene/>. В `scene/content.js` используйте только проверенный код. Для подключения внешнего агента выполните следующую команду в другом терминале и добавьте полученные настройки в клиент.

```sh
node bin/scene/cli.mjs config --port 5180
```

Опубликованные приложения могут отличаться от этой ветки. [macOS](https://github.com/HaD0Yun/cozyclay-releases/releases/latest/download/CozyClay.dmg) · [Windows](https://github.com/HaD0Yun/CozyClay/releases/download/windows-installer/CozyClay-Setup.exe) · [npm](https://www.npmjs.com/package/cozyclay)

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
| [`INSTALL_FOR_AGENTS.md`](../../INSTALL_FOR_AGENTS.md) | Установка, запуск и подключение, написано для ИИ-агентов |
| [`docs/agent-cli.md`](../agent-cli.md) | `cclay scene` |
| [`mcp/README.md`](../../mcp/README.md) | Инструменты MCP и live-протокол |
| [`scene/README.md`](../../scene/README.md) | `cclay-scene` |
| [`docs/privacy.md`](../privacy.md) | Анонимная телеметрия и как её отключить (`cclay telemetry off`) |

Правила участия описаны в [`AGENTS.md`](../../AGENTS.md). Открывайте пул-реквесты в `main`. Новые участники подписывают [CLA](../../CLA.md) комментарием в своём пул-реквесте.

## Скиллы для агентов

Плагин запускает `npx cozyclay mcp` в каталоге проекта и не открывает порт, пока сцена не сохранена. [`plugins/cozyclay`](../../plugins/cozyclay) · [`.agents/plugins`](../../.agents/plugins/marketplace.json) · [`INSTALL_FOR_AGENTS.md`](../../INSTALL_FOR_AGENTS.md)

## Лицензия

AGPL-3.0-or-later. См. [`LICENSE`](../../LICENSE), [`LICENSING.md`](../../LICENSING.md) и
[`THIRD_PARTY_NOTICES.md`](../../THIRD_PARTY_NOTICES.md). Сделано [Doyun Ha](https://github.com/HaD0Yun).
