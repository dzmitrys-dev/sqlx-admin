# Phase 3: Schema Introspection & Read-Only Browser - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md - this log preserves the alternatives considered.

**Date:** 2026-12-20
**Phase:** 3-Schema Introspection & Read-Only Browser
**Areas discussed:** SchemaGraph & introspection, Query engine, UI stack (--auto: all areas auto-selected)

---

## SchemaGraph & introspection

| Question | Options considered | Selected |
|---|---|---|
| Форма SchemaGraph? | Мутабельный граф с методами / immutable owned + Arc<RwLock> | **Immutable owned struct в Arc<RwLock<SchemaGraph>>** |
| Источник метаданных? | information_schema / pg_catalog | **pg_catalog через sqlx row structs, один запрос на концерн** |
| Как защищаются идентификаторы? | Экранирование строкой / TableId newtype + allowlist + quoting | **TableId newtype, allowlist, double-quoted** |
| Как выбирается display-колонка FK? | Всегда PK / эвристика name,title,email,slug→PK | **Эвристика с fallback на PK** |
| Поведение /schema/refresh? | Только GET / GET+POST, swap под write-lock | **GET+POST, атомарный swap, старый граф при ошибке** |

## Query engine

| Question | Options considered | Selected |
|---|---|---|
| Пагинация? | Без лимита / default 25 + cap 100 | **page 1-based, per_page 25, hard cap 100** |
| Подсчёт строк? | Всегда COUNT / reltuples при большой оценке | **COUNT, reltuples свыше 100k** |
| Сортировка? | Любая колонка / allowlist + enum направления | **Allowlist, enum, default PK asc, иначе 400** |
| Поиск? | Конкатенация в SQL / bound ILIKE | **`ILIKE '%' \|\| $n \|\| '%'` через bind** |
| Фильтры? | Только eq / набор операторов | **eq, contains, gt, lt, is null; allowlist пары column+operator** |
| Composite PK в detail? | Отложить до фазы 4 / минимальный tuple codec | **Минимальный codec в фазе 3, полный в фазе 4** |
| Глубокие страницы? | Всегда OFFSET / keyset fallback | **Keyset после 10 000 строк, режим указан в ответе** |
| Где живёт построение SQL? | В handlers / один query-builder модуль | **Один модуль: SELECT/WHERE/ORDER/LIMIT, всё bound** |

## UI stack

| Question | Options considered | Selected |
|---|---|---|
| Шаблоны и ассеты? | Node-сборка / Askama + rust-embed | **Askama (layout/list/detail) + rust-embed (alpine, CSS, icons) с mime_guess** |
| Состояние таблицы? | Собственный JS / Alpine dataTable() | **Alpine dataTable() + history.replaceState; dark mode localStorage + prefers-color-scheme** |
| Качество UI? | Без формальных требований / checklist | **375/768/1024/1440, focus states, 4.5:1, keyboard; запись в docs/frontend.md** |
| Через какой скилл делается UI? | Напрямую / ui-ux-pro-max | **ui-ux-pro-max (указание пользователя + UI-05), установка `npx -y ui-ux-pro-max-cli init` при отсутствии** |

---

## the agent's Discretion

- Точные имена шаблонов сверх трёх перечисленных, организация CSS, разметка пагинации, организация тестов.
- Разделитель минимального tuple codec (должен round-trip через один decoded-сегмент).
- Форма introspection-запросов (отдельные запросы или join) при сохранении контракта D-02.

## Deferred Ideas

- FK combobox, формы, CSRF, audit viewer — фазы 4–5.
- Bulk actions, saved views, export — v2 backlog.
