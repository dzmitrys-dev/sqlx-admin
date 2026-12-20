# Phase 1: Workspace Foundation & Core Contract - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-20
**Phase:** 1-Workspace Foundation & Core Contract
**Areas discussed:** Route parser, Dispatcher skeleton, Ошибки и HTTP-типы

---

## Route parser

### Q1: Как {pk} в /{table}/{pk} представлен в Route enum сейчас, с прицелом на composite primary keys в фазе 4?

| Option | Description | Selected |
|--------|-------------|----------|
| Enum + pk: String | Route::Row { table, pk: String }; в фазе 4 pk станет PrimaryKey без ломки enum | ✓ |
| Enum + pk как raw remainder | Захват всего после /{table}/; усложняет приоритет /{table}/new | |
| Enum + pre-decoded segments | Сегменты сразу Vec<String>; больше логики парсинга в фазе 1 | |

**User's choice:** Enum + pk: String
**Notes:** Composite keys остаются на фазу 4 через смену типа поля, а не формы enum.

### Q2: Как route parser обрабатывает неоднозначные пути?

| Option | Description | Selected |
|--------|-------------|----------|
| Строго + percent-decode | Точное совпадение сегментов, /users/ = 404 | |
| Нормализация пути | Обрезка trailing slash и пустых сегментов | |
| Нормализация + 301 redirect | Нормализовать и отдать 301 на канонический URL | ✓ |

**User's choice:** Нормализация + 301 redirect
**Notes:** Каждый сегмент percent-decode-ится до сопоставления.

### Q3: Где решается HTTP-метод?

| Option | Description | Selected |
|--------|-------------|----------|
| Path-only enum + 405 в dispatcher | Route описывает только путь; handle() матчит (method, route) | ✓ |
| Метод внутри Route enum | Route::Get/Post(...); enum разрастается с мутациями | |
| Игнорировать метод в фазе 1 | Все маршруты GET; контракт придётся переделывать в фазе 4 | |

**User's choice:** Path-only enum + 405 в dispatcher
**Notes:** 405 сопровождается заголовком Allow.

### Q4: Парсить ли query string уже в фазе 1?

| Option | Description | Selected |
|--------|-------------|----------|
| Хранить raw, парсить в фазе 3 | query_string остаётся строкой; парсинг делает query engine | ✓ |
| Парсить в мультимапу сейчас | serde_urlencoded уже в стеке | |
| Типизировать параметры сейчас | ListParams в core заранее; риск переделки | |

**User's choice:** Хранить raw, парсить в фазе 3

### Q5: Как устроен маршрут /assets/{file}?

| Option | Description | Selected |
|--------|-------------|----------|
| Вложенный путь | Route::Asset { path: Vec<String> } — всё после /assets/ | ✓ |
| Один сегмент | Только /assets/app.css | |
| Один сегмент + валидация типа | Ранний 404 на мусор, меньше гибкости | |

**User's choice:** Вложенный путь
**Notes:** Соответствует нативной модели вложенных путей rust-embed.

### Q6: Как разрешается конфликт между статическими маршрутами и /{table}?

| Option | Description | Selected |
|--------|-------------|----------|
| Статические всегда выигрывают | Порядок: статика → /{table}/new → /{table}/{pk} → /{table} | ✓ |
| Schema-aware разрешение | Диспетчер решает по SchemaGraph; зависимость от фазы 3 | |
| Статика + явный резерв-список | Сейчас статика, позже можно добавить schema-aware | |

**User's choice:** Статические всегда выигрывают
**Notes:** Зарезервированные имена документируются и тестируются.

### Q7: Какую валидацию {table} выполняет парсер в фазе 1?

| Option | Description | Selected |
|--------|-------------|----------|
| Любой непустой сегмент | Allowlist против SchemaGraph остаётся фазе 3 | ✓ |
| Identifier-ish валидация | [A-Za-z0-9_-]+ с 400 до базы | |
| Строгая PostgreSQL-валидация | Unicode, лимит 63 байта; дублирует каталог | |

**User's choice:** Любой непустой сегмент

### Q8: Что делать при некорректном percent-encoding?

| Option | Description | Selected |
|--------|-------------|----------|
| 400 Bad Request | Типизированный AdminError::BadRequest, без паники | ✓ |
| Lossy decode | U+FFFD может молча исказить pk | |
| Пропускать как есть | Противоречит нормализации | |

**User's choice:** 400 Bad Request

---

## Dispatcher skeleton

### Q1: Что handle возвращает для маршрутов без обработчика?

| Option | Description | Selected |
|--------|-------------|----------|
| 501 NotImplemented | AdminError::NotImplemented { route }; все 8 маршрутов тестируемы | ✓ |
| Placeholder HTML для / | Минимальная Askama-страница; UI-фаза не начата | |
| 404 для нереализованных | Смешивает «маршрут есть» и «маршрута нет» | |

**User's choice:** 501 NotImplemented

### Q2: Какую форму имеет AdminPanel в фазе 1?

| Option | Description | Selected |
|--------|-------------|----------|
| Минимальный скелет | AdminPanel { config }; PgPool и SchemaGraph в фазе 3 | ✓ |
| Полный builder по SPEC | builder(pool).build().await; часть полей мертва до фазы 3 | |
| Средний: pool + config | Пул сразу, граф позже | |

**User's choice:** Минимальный скелет

### Q3: Где срезается mount base path и где хранится base_path?

| Option | Description | Selected |
|--------|-------------|----------|
| Адаптеры срезают, config хранит base path | AdminRequest.path относительный; base_path в AdminConfig | ✓ |
| Core срезает сам | Одна strip-логика, но core знает про монтирование | |
| base_path в AdminRequest | Гибче для мульти-маунта, раздувает DTO | |

**User's choice:** Адаптеры срезают, config хранит base path

### Q4: Как модель ответа представляет HTML, JSON, ассеты и redirect?

| Option | Description | Selected |
|--------|-------------|----------|
| Типизированный Body enum | ResponseBody { Empty, Html, Json, Bytes } + конструкторы с Content-Type | ✓ |
| Сырые байты + заголовки | Просто, но Content-Type ставит каждый handler | |
| enum Empty/Html/Bytes | Без Json; теряется типобезопасность fk-lookup | |

**User's choice:** Типизированный Body enum

---

## Ошибки и HTTP-типы

### Q1: Какие типы использовать для method/status/headers?

| Option | Description | Selected |
|--------|-------------|----------|
| http crate | http::Method/StatusCode/HeaderMap; CORE-03 запрещает axum/actix, не http | ✓ |
| Собственные типы | Полный контроль, но маппинг и дублирование в адаптерах | |
| Гибрид | http для method/status, свои заголовки | |

**User's choice:** http crate

### Q2: Какие варианты AdminError заводим в фазе 1?

| Option | Description | Selected |
|--------|-------------|----------|
| Минимальный набор фазы 1 | BadRequest, NotFound, MethodNotAllowed, NotImplemented, Internal | |
| Полная таксономия сразу | Включая Database, CsrfInvalid, ReadOnly, MaskedColumn, Forbidden | ✓ |
| Только NotImplemented | Самый YAGNI-вариант; 400/404/405 уже нужны тестам | |

**User's choice:** Полная таксономия сразу

### Q3: Где живёт маппинг AdminError → HTTP-ответ?

| Option | Description | Selected |
|--------|-------------|----------|
| Маппинг + рендер в core | status_code() и into_response() -> AdminResponse; адаптеры тонкие | ✓ |
| Маппинг в адаптерах | Дублирование дважды, HTML ошибок в адаптерах | |
| Гибрид | Статус в core, тело в адаптерах | |

**User's choice:** Маппинг + рендер в core

### Q4: Как выглядит тело ответа для ошибки в фазе 1?

| Option | Description | Selected |
|--------|-------------|----------|
| text/plain сейчас, HTML в фазе 3 | Код + сообщение; Askama-страница с UI-фазой | ✓ |
| JSON всегда | Удобно для API, странно для HTML-страниц | |
| Пустое тело | Безопасно, но хуже для отладки и тестов | |

**User's choice:** text/plain сейчас, HTML в фазе 3
**Notes:** Сырой sqlx::Error не выводится в тело.

---

## the agent's Discretion

- CI pipeline structure (расширение quality.yml vs отдельный Rust workflow, кэш, когда появляется PostgreSQL service).
- Версии внутренних крейтов и порядок зависимостей в workspace.
- Содержимое v0.0.1 плейсхолдеров и передача cargo publish мейнтейнеру (нужен его токен).
- Организация тестов и именование фикстур.

## Deferred Ideas

None — discussion stayed within phase scope.
