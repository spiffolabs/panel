<div align="center">

<img src="docs/assets/spiffo-panel-logo.svg" alt="Spiffo Panel" width="340" />

# SPIFFO PANEL

**Ваш сервер. Ваши правила. Без сюрпризов.**

Панель управления выделенными серверами Project Zomboid на вашем оборудовании.
Rust + Tokio · Vue 3 + TypeScript · Docker-in-Docker.

`RCON` · `Живые логи` · `Игроки` · `Мастерская Steam` · `Полный конфиг` · `Сжатые бэкапы` · `Жёсткие лимиты`

[![GitHub stars](https://img.shields.io/github/stars/spiffolabs/panel?style=for-the-badge&logo=github&labelColor=0d1111&color=812d32)](https://github.com/spiffolabs/panel/stargazers)
[![GitHub forks](https://img.shields.io/github/forks/spiffolabs/panel?style=for-the-badge&logo=github&labelColor=0d1111&color=c85b35)](https://github.com/spiffolabs/panel/forks)
[![GitHub issues](https://img.shields.io/github/issues/spiffolabs/panel?style=for-the-badge&logo=github&labelColor=0d1111&color=d8aa54)](https://github.com/spiffolabs/panel/issues)
[![Last commit](https://img.shields.io/github/last-commit/spiffolabs/panel/master?style=for-the-badge&logo=github&labelColor=0d1111&color=788d4e)](https://github.com/spiffolabs/panel/commits/master)

[![Rust](https://img.shields.io/badge/Rust-Axum%20%2B%20Tokio-0d1111?style=for-the-badge&logo=rust&logoColor=f4f0e5&labelColor=0d1111&color=c85b35)](#режимы-работы)
[![Vue 3](https://img.shields.io/badge/Vue-3%20%2B%20TypeScript-0d1111?style=for-the-badge&logo=vuedotjs&logoColor=4fc08d&labelColor=0d1111&color=42b883)](#разработка)
[![Docker](https://img.shields.io/badge/Docker-DinD%20runtime-0d1111?style=for-the-badge&logo=docker&logoColor=white&labelColor=0d1111&color=2496ed)](#режимы-работы)
[![SQLite](https://img.shields.io/badge/Database-SQLite-0d1111?style=for-the-badge&logo=sqlite&logoColor=white&labelColor=0d1111&color=83b5b2)](#архитектура)

[English](README.md) · **Русский**

</div>

![Панель Spiffo Panel](frontend/screenshots/ru/dashboard-1440x900.png)

> Spiffo Panel — независимый community-проект. Не связан с The Indie Stone.

---

## Что умеет

- **Управление сервером без догадок** — запуск / остановка / перезапуск / сохранение
  с обязательным сохранением мира перед каждой остановкой, корректный RCON `quit`
  и принудительное завершение как fallback. Живой статус, health-проверки и полный
  журнал аудита.
- **Консоль, которую приятно читать** — цветной фильтруемый поток логов через SSE,
  поиск, пауза/автопрокрутка, скачивание, история команд и быстрые RCON-действия.
- **Игроки под контролем** — онлайн-состав из RCON, история игроков, кик/бан/разбан,
  белый список, уровни доступа, объявления и аватары Steam.
- **Моды через Мастерскую Steam** — поиск, метаданные, добавление/удаление/порядок,
  синхронизация `WorkshopItems=` и `Mods=`, отслеживание необходимости перезапуска.
- **Все настройки, а не подмножество** — удобные редакторы `servertest.ini` и
  `SandboxVars.lua` с категориями, валидацией, расширенными полями и редактором
  исходника. Ничего не спрятано; неизвестные ключи остаются доступными для правки.
- **Бэкапы, которым можно доверять** — сохранение перед копированием, архивы
  `zstd`/`gzip`, контрольные суммы SHA-256, политики хранения, скачивание и
  восстановление со страховочной копией.
- **Docker-in-Docker с жёсткими лимитами** — панель управляет изолированными
  PZ-контейнерами внутри отдельного DinD-демона с жёсткими лимитами CPU, RAM и PID
  и контролируемым дисковым бюджетом. Лимиты отдельных серверов работают поверх этого.
- **Одна понятная команда** — прозрачный установщик, который проверяет хост,
  генерирует секреты, настраивает лимиты, собирает образы, запускает стек и
  проверяет его здоровье.

## Скриншоты

| Консоль | Конфигурация |
|---|---|
| ![Консоль](frontend/screenshots/ru/console-1440x900.png) | ![Конфигурация](frontend/screenshots/ru/config-1440x900.png) |
| **Игроки** | **Моды** |
| ![Игроки](frontend/screenshots/ru/players-1440x900.png) | ![Моды](frontend/screenshots/ru/mods-1440x900.png) |
| **Резервные копии** | **Настройки сервера** |
| ![Резервные копии](frontend/screenshots/ru/backups-1440x900.png) | ![Настройки сервера](frontend/screenshots/ru/settings-1440x900.png) |
| **Система** | **Вход** |
| ![Система](frontend/screenshots/ru/system-1440x900.png) | ![Вход](frontend/screenshots/ru/login-1440x900.png) |

Мобильная версия:

| Обзор | Вход |
|---|---|
| ![Мобильный обзор](frontend/screenshots/ru/dashboard-390x844.png) | ![Мобильный вход](frontend/screenshots/ru/login-390x844.png) |

Больше в [`frontend/screenshots/`](frontend/screenshots/).

---

## Быстрый старт (одна команда)

Требования: Linux x86_64, Docker 24+ с Compose v2.24+, 4+ ГБ RAM,
20+ ГБ свободного диска. По умолчанию используется приватный Docker-in-Docker.

```bash
git clone https://github.com/spiffolabs/panel.git spiffo-panel
cd spiffo-panel
./install.sh
```

Установщик объясняет каждый шаг, генерирует секреты, спрашивает лимиты панели и DinD
(или принимает флаги/переменные окружения), записывает `.env` с `chmod 600`, собирает
образы и дожидается реального healthcheck. Используйте `--dry-run`, чтобы увидеть план
без изменений. После завершения откройте напечатанный URL и пройдите мастер первичной
настройки (администратор + название панели).

Неинтерактивная установка с явными лимитами:

```bash
SPIFFO_DIND_CPUS=4 SPIFFO_DIND_MEMORY=8g SPIFFO_DIND_DISK_GB=100 \
  ./install.sh --non-interactive --dind --port 8080 --data-dir /srv/spiffo
```

Если предпочитаете сокет хостового Docker вместо DinD:

```bash
./install.sh --socket
```

Запустите `./install.sh --help`, чтобы увидеть все флаги, включая `--dry-run`,
`--no-start`, `--skip-build`, `--dev` и параметры PZ-образа. Установщик идемпотентен
и никогда не перезаписывает существующий `.env` без резервной копии.

После установки:

```bash
docker compose logs -f api      # логи панели
docker compose ps               # состояние сервисов
./install.sh                    # безопасный повторный запуск / перенастройка
```

## Разработка

Два терминала, Docker для demo-режима не нужен:

```bash
# 1 — бэкенд с живым симулированным PZ-сервером (сид, логи, игроки, бэкапы)
cd backend
SPIFFO_RUNTIME=mock SPIFFO_DATA_DIR=./data cargo run

# 2 — фронтенд
cd frontend
npm install
npm run dev            # http://localhost:5173
```

Откройте `http://localhost:5173`, пройдите мастер настройки, и seeded-сервер
**Riverside Requiem** готов к работе. Mock-рантайм создаёт настоящие файлы мира,
настоящие сжатые бэкапы, живые логи и правдоподобные метрики.

Работа только над интерфейсом на фикстурах:

```bash
cd frontend
VITE_MOCK=1 npm run dev   # демо-вход: admin / spiffo-admin
```

Проверки качества:

```bash
cd backend  && cargo fmt --check && cargo test && cargo clippy --all-targets -- -D warnings
cd frontend && npm run build
```

## Архитектура

```
Браузер (Vue 3 SPA)
   │ REST /api/v1 + SSE
   ▼
Spiffo API (Rust · Axum · Tokio · SQLx/SQLite)
   │ Runtime trait
   ├── DockerRuntime (Bollard) ──► DinD ──► PZ-контейнеры + named volumes
   └── MockRuntime  (dev/demo)
   │
   ├── RCON-клиент (Source RCON)
   ├── Steam Web API (метаданные Мастерской, аватары)
   └── Бэкапы (tar + zstd/gzip, контрольные суммы, хранение)
```

- Полный контракт API: [`docs/API.md`](docs/API.md)
- Архитектура и решения: [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md)
- Дизайн-система: [`docs/DESIGN.md`](docs/DESIGN.md)
- Деплой, DinD, обновления и диагностика: [`docs/DEVOPS.md`](docs/DEVOPS.md)

## Режимы работы

| Режим | Назначение | Поведение |
|---|---|---|
| `docker` | production | Панель управляет PZ-контейнерами через Docker Engine API (по умолчанию DinD, опционально сокет хоста). |
| `mock` | dev, demo, CI | Полноценная симуляция: seeded-сервер, генерируемые логи/игроки/метрики, настоящие архивы бэкапов. |

Режим задаётся через `SPIFFO_RUNTIME` в `.env`. Ошибки Docker возвращаются как
понятные `503` с диагностикой в разделе **Система**, без падений и фейковых данных.

## Конфигурация

Основные параметры (все описаны в `.env.example`):

| Переменная | По умолчанию | Назначение |
|---|---|---|
| `PANEL_PORT` | `8080` | Публичный HTTP-порт панели |
| `SPIFFO_RUNTIME` | `docker` | `docker` или `mock` |
| `SPIFFO_DOCKER_HOST` | `tcp://dockerproxy:2375` | Адрес Docker API (внутренний socket proxy; `unix:///var/run/docker.sock` в socket-режиме) |
| `SPIFFO_DATA_DIR` | `/data` | SQLite, кэш мира, состояние панели |
| `SPIFFO_STEAM_API_KEY` | пусто | Включает поиск по Мастерской и аватары |
| `SPIFFO_DIND_CPUS` | установщик | Жёсткий лимит CPU для DinD |
| `SPIFFO_DIND_MEMORY` | установщик | Жёсткий лимит RAM для DinD |
| `SPIFFO_DIND_DISK_GB` | установщик | Контролируемый дисковый бюджет |
| `SPIFFO_PZ_IMAGE` | `spiffo/pz-server:latest` | Образ PZ-сервера |
| Диапазоны портов PZ | `16261-16300/udp` наружу, `27015-27040/tcp` внутри | Игровой трафик и RCON |

Ключ Steam API также можно сохранить позже в **Система → Steam**. В интерфейсе он
доступен только на запись, хранится на сервере и никогда не возвращается через API.

## Бэкапы и безопасность

- Мир сохраняется через RCON перед остановкой, перезапуском и бэкапом.
- Архивы — `tar` + `zstd` (по умолчанию) или `gzip`, с контрольной суммой SHA-256.
- Хранение по дням и количеству; работающий бэкап нельзя удалить. Страховочные копии
  восстановления закреплены вне обычной квоты (со своим лимитом).
- Восстановление всегда останавливает сервер, создаёт страховочную копию,
  восстанавливает мир и автоматически откатывается при любой ошибке.
- Бэкапы лежат в отдельном томе от состояния панели. Копируйте их за пределы хоста
  для настоящего disaster recovery.

## Безопасность

- Единый администратор, хеши Argon2id, HS256 JWT с настраиваемым TTL и отзывом при
  выходе, ограничение попыток входа, журнал аудита.
- SSE-токены привязаны к запросу; обычные маршруты требуют заголовок Authorization.
- Секреты панели (ключ подписи JWT, ключ Steam API) доступны только на запись и
  никогда не возвращаются API; сгенерированный `.env` имеет права `chmod 600`.
  Аутентифицированный администратор видит конфигурацию сервера, включая RCON-пароль.
- DinD-демон слушает только unix-сокет; socket proxy публикует его API-контейнеру
  только по внутренней сети. TCP-порт Docker API не публикуется, а PZ-контейнеры
  не могут до него достучаться. RCON остаётся внутри; наружу публикуются только
  UDP-порты игры.
- Для доступа не только с localhost ставьте Spiffo за TLS (Caddy/nginx/Traefik).

## Структура проекта

```
backend/     Rust API, рантаймы, RCON, парсеры конфигов, бэкапы, планировщик
frontend/    Vue 3 + TypeScript + Tailwind SPA
deploy/      nginx, DinD/socket-оверрайды, образ PZ-сервера, диагностика
docs/        контракт API, архитектура, дизайн-система, деплой
install.sh   установщик одной командой
```

## Статус

MVP полностью работает end-to-end в mock-режиме и с настоящим Docker-демоном.
В планах: многопользовательский RBAC, вход через Steam, мультихост-оркестрация,
плановые обновления версии PZ, подписанные короткоживущие ссылки на скачивание,
более подробная аналитика игроков.

---

Сделано для владельцев серверов, которые предпочитают играть, а не сидеть над терминалом.
