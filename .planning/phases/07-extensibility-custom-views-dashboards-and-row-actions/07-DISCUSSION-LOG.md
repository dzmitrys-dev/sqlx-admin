# Phase 7: Extensibility: custom views, dashboards and row actions - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md - this log preserves the alternatives considered.

**Date:** 2026-12-23
**Phase:** 7 - Extensibility: custom views, dashboards and row actions
**Areas discussed:** Action UX, View toolkit, Dashboard composition, Action semantics, Arm details, Template hook, Widget API, Write-API scope

---

## Action UX

| Option | Description | Selected |
|--------|-------------|----------|
| Inline arm как у Delete | Единый язык с Delete (open-ui Snippets 022): первый тап арм-ит, второй подтверждает, Esc отменяет; fallback на нативный confirm без JS | ✓ |
| Нативный confirm() | Как сейчас: `confirm('...')`, просто и без JS, но выбивается из дизайн-системы | |
| Без встроенного подтверждения | Подтверждение - ответственность handler'а | |

**User's choice:** Inline arm как у Delete
**Notes:** Согласуется с уже реализованным Delete и дисциплинами open-ui.

---

## View toolkit

| Option | Description | Selected |
|--------|-------------|----------|
| Хелперы дизайн-системы | Таблица по схеме, бейджи, тулбар, карточки | ✓ |
| Только сырой HTML | Максимум свободы | ✓ |
| Хук на свой шаблон | Пользователь приносит Askama-шаблон | ✓ |

**User's choice:** Все три варианта для гибкости
**Notes:** Предпочтение гибкости: варианты должны сосуществовать, а не исключать друг друга.

---

## Dashboard composition

| Option | Description | Selected |
|--------|-------------|----------|
| Оба: home_view + виджеты | Замена главной и секции на штатном дашборде | ✓ |
| Только home_view | Как сейчас | |
| Только виджеты | Секции на штатном дашборде | |

**User's choice:** Оба
**Notes:** EXT-04 (виджеты) добавляется к уже реализованному home_view.

---

## Action semantics

| Option | Description | Selected |
|--------|-------------|----------|
| Транзакция + аудит-хелпер | ctx.transaction() и запись в _admin_audit_logs | ✓ |
| Только pool | Как сейчас | ✓ |
| Полные write-API | create/update/delete с RETURNING и аудитом | ✓ |

**User's choice:** Все возможности для гибкости
**Notes:** Пользователь хочет и низкоуровневый доступ, и готовые хелперы.

---

## Arm details

| Option | Description | Selected |
|--------|-------------|----------|
| Danger-only, сброс по уходу | Arm только для danger; сброс по Esc, клику мимо и потере фокуса; одна armed-кнопка | ✓ |
| Все POST, сброс вручную | Armed переживает уход фокуса | |
| Все с confirm, авто-таймаут | Плюс авто-сброс через 5 с | |

**User's choice:** Danger-only, сброс по уходу
**Notes:** Безопасность важнее простоты: armed не остаётся незаметно «заряженным».

---

## Template hook

| Option | Description | Selected |
|--------|-------------|----------|
| Пользователь рендерит сам | Свой Askama → HTML → ctx.page() | ✓ |
| Реестр шаблонов | Регистрация шаблона по имени | ✓ |
| Композитор секций | ctx.section(title, html) и т.п. | ✓ |

**User's choice:** Все три
**Notes:** Опять максимальная гибкость; подходы должны комбинироваться.

---

## Widget API

| Option | Description | Selected |
|--------|-------------|----------|
| Builder + async-замыкание | Widget::new("Metrics", handler) в порядке регистрации | ✓ |
| Декларативные виджеты | Счётчик таблицы, link-card, badge-list | ✓ |
| Сетка с placement | Явные позиции main/side/top и размер | ✓ |

**User's choice:** Все три
**Notes:** Гибкость: простой путь по умолчанию, но доступны все формы.

---

## Write-API scope

| Option | Description | Selected |
|--------|-------------|----------|
| Типизированные операции + аудит | create/update/delete с RETURNING и аудитом в одной транзакции | ✓ |
| Низкоуровневый form-API | FormField/FieldValue и parse_form() | ✓ |
| Замыкание на транзакцию | ctx.write(|tx| async {...}) | ✓ |

**User's choice:** Все три
**Notes:** Пользователь предпочитает composable API, где доступны все уровни.

---

## the agent's Discretion

- Имена и сигнатуры хелперов view toolkit, типы placement для виджетов и обёртки write-API.
- Как шарить arm-состояние между кнопками (Alpine store или локально).
- Организация тестов для новых путей.

## Deferred Ideas

Нет - обсуждение осталось в границах фазы. EXT-01 (authorizer) и EXT-03 (i18n) - отдельные v2-требования.
