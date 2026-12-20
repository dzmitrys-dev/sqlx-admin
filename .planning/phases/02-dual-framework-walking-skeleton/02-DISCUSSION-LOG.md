# Phase 2: Dual-Framework Walking Skeleton - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md - this log preserves the alternatives considered.

**Date:** 2026-12-20
**Phase:** 2-Dual-Framework Walking Skeleton
**Areas discussed:** Mount API, Base path, Shared E2E suite, Translation details (--auto: all areas auto-selected)

---

## Mount API

| Question | Options considered | Selected |
|---|---|---|
| Форма mount API? | Extension trait на `AdminPanel` / свободная функция / `From`-impl | **Extension trait, consuming self, имена по SPEC §4.5** (`into_axum_router`, `into_actix_scope`) |
| Аргумент base path? | Без аргумента (nest снаружи) / аргумент у обоих методов | **Аргумент `base_path` у обоих методов** (отклонение от SPEC §4.5 для Axum задокументировано) |
| Зависимости адаптеров? | Минимальные (только фреймворк) / + core path dep / + tower всегда | **axum 0.8 + tower (dev), actix-web 4, core path dep** |
| Где живёт общий перевод типов? | В каждом адаптере / в core / в отдельном крейте | **Общие хелперы в core; адаптеры только извлекают** |

## Base path

| Question | Options considered | Selected |
|---|---|---|
| Кто срезает mount-префикс? | Core сам / фреймворк (nest/scope) / адаптер вручную | **Фреймворк (Router::nest / web::scope), адаптер монтирует на base_path** |
| Источник истины base_path? | AdminConfig / аргумент метода / оба | **AdminConfig; адаптер пишет туда же аргумент** |
| Чем доказывается рендер base path в фазе 2? | HTML шаблоном (ещё нет) / 301 Location / meta-тегом | **301 Location с префиксом** |
| Сколько префиксов в E2E? | Один / два | **Два: `/admin` и `/internal/db`** |

## Shared E2E suite

| Question | Options considered | Selected |
|---|---|---|
| Где живёт suite? | В каждом адаптере через `#[path]` / в umbrella / отдельный крейт | **Отдельный непубликуемый workspace-крейт `crates/sqlx-admin-e2e` (`publish = false`)** |
| Как поднимаются серверы? | Живой TCP-сервер / in-process | **In-process: `tower::ServiceExt::oneshot` (Axum), `actix_web::test` (Actix)** |
| Что сравнивается? | Только статусы / статус + заголовки / полный ответ | **status, Content-Type, Allow/Location, body bytes: Axum vs Actix vs прямой `handle`** |
| Что покрывает таблица? | Только happy path / всё | **8 маршрутов + 405 + 301 + 400 + 404, два префикса** |

## Translation details

| Question | Options considered | Selected |
|---|---|---|
| Cookies? | `cookie` crate / ручной парсинг в каждом адаптере / общий helper в core | **Общий helper в core; в ответе отдельные `Set-Cookie`** |
| Actix `http` 0.2 типы? | Пропускать в core / конвертировать на границе / свой DTO | **Конвертация на границе адаптера в `http` 1.x** |
| AdminActor? | Из extensions / из заголовка / параметром | **Из request extensions, default `None`** |
| LOC-лимит < 500? | Не проверять / тест в крейте / CI-скрипт | **Тест/CI-проверка в каждом адаптере** |

---

## the agent's Discretion

- Точные имена/сигнатуры хелперов на DTO, размер таблицы запросов E2E, форма LOC-проверки.
- Один интеграционный файл или несколько модулей в E2E-крейте.
- Имена feature-флагов внутри адаптеров (не требуются ADAPT-01/02).

## Deferred Ideas

None - discussion stayed within phase scope.
