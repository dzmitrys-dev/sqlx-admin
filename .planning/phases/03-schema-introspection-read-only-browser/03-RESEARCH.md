# Phase 3: Schema Introspection & Read-Only Browser - Research

**Researched:** 2026-12-20
**Domain:** PostgreSQL catalog introspection, safe dynamic SQL (SQLx 0.9 + QueryBuilder), Askama 0.16 SSR, rust-embed assets, Alpine.js 3 CSP build
**Confidence:** HIGH для стека и ключевых API (версии и поведение проверены компиляцией в пробном крейте и живой PostgreSQL 17), MEDIUM для отдельных архитектурных решений (async-контракт `handle`, семантика keyset-курсора), которые требуют подтверждения при планировании.

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions
- **D-01:** `SchemaGraph` is an immutable owned struct: `tables: BTreeMap<TableId, TableInfo>` (columns, primary key, foreign keys), `enums: BTreeMap<String, Vec<String>>`; the panel holds it as `Arc<RwLock<SchemaGraph>>` (the Phase 1 minimal `AdminPanel` grows its pool + graph here).
- **D-02:** Introspection queries `pg_catalog` (pg_class, pg_attribute, pg_constraint, pg_type, pg_enum) through sqlx row structs, one query per concern (tables, columns, FKs, enums), run at startup and on refresh. Allowed schemas default to `["public"]`; `_sqlx_migrations` and `_admin_audit_logs` are always excluded.
- **D-03:** `TableId` is a newtype over (schema, name) with a quoting helper; every identifier crossing into SQL goes through the graph allowlist and is double-quoted (internal quotes doubled). Raw names are never interpolated.
- **D-04:** Foreign-key display column heuristic: prefer `name`, `title`, `email`, `slug`, else the parent primary key. Column metadata carries data_type, udt_name, is_nullable, column_default, is_primary_key, character_maximum_length.
- **D-05:** `/schema/refresh` rebuilds under the write lock and swaps atomically; failures map to `AdminError` and keep the previous graph. Both GET and POST are accepted (Phase 1 dispatcher decision).
- **D-06:** Pagination: `?page` (1-based, default 1), `?per_page` (default 25, hard server-side cap 100). Row counts are exact via COUNT for small tables and approximated from `pg_class.reltuples` when the estimate exceeds 100 000.
- **D-07:** Sorting: `?sort=<column>&dir=asc|desc`, allowlisted against the graph, direction is an enum, default is primary-key ascending. Invalid column/direction is a typed 400.
- **D-08:** Search: `?q` over configured search columns or all string-typed columns, bound as `ILIKE '%' || $n || '%'` - never concatenated into SQL.
- **D-09:** Filters: `?filter[<column>]=<value>` with the v0.1 operator set (eq default, contains, gt, lt, is null) resolved from an allowlisted column+operator pair; every value goes through `QueryBuilder::push_bind`.
- **D-10:** Detail view reads one record by primary key. Phase 3 introduces a minimal `PrimaryKey` tuple codec over the single decoded path segment (separator-based), which Phase 4 replaces with the property-tested codec; composite keys work in list/detail from day one.
- **D-11:** Deep pages fall back to keyset pagination when `page * per_page` exceeds 10 000, keyed on the active sort column plus the primary key as tiebreaker; the response states which mode was used.
- **D-12:** One query-builder module owns SELECT list, WHERE, ORDER BY and LIMIT/OFFSET; QUERY-07 is proven by hostile-identifier fixtures that never reach SQL and by tests asserting all values are bound.
- **D-13:** Askama templates in core (`layout.html`, `list.html`, `detail.html`) with a sidebar of graph tables, and `rust-embed` assets (vendored `alpine.min.js`, CSS, icons) served from `/assets` with `mime_guess` MIME types.
- **D-14:** Alpine `dataTable()` owns search/filter/sort URL state via `history.replaceState`; dark/light mode follows `localStorage` + `prefers-color-scheme`; FK combobox is deferred to Phase 4.
- **D-15:** Responsive at 375/768/1024/1440 px with visible focus states, 4.5:1 contrast and keyboard operability; design decisions are recorded in `docs/frontend.md`.
- **D-16:** ALL UI/UX work (templates, styling, docs-site visuals, design tokens, a11y review) goes through the `ui-ux-pro-max` skill, per the user's explicit instruction and UI-05. If it is not installed in the environment, install it with `npx -y ui-ux-pro-max-cli init` before starting UI work and record the outcome in `docs/frontend.md`; never hand-roll a new visual language.

### the agent's Discretion
- Exact template file names beyond the three listed, CSS organization, pagination widget markup, and test organization.
- Exact separator for the minimal Phase 3 tuple codec (must round-trip through one decoded segment).
- Introspection query shape (separate queries vs joins) as long as D-02's per-concern contract and typed row structs hold.

### Deferred Ideas (OUT OF SCOPE)
- FK lookup endpoint + Alpine combobox, forms, CSRF, audit viewer - phases 4-5.
- Bulk actions, saved views, export - v2 backlog.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| SCHEMA-01 | `SchemaGraph` discovers tables and views in allowed schemas, excluding `_sqlx_migrations` and internal audit tables. | Catalog query A проверен на живой БД: relkind `r,p,v,m,f`, `NOT relispartition`, allowlist схем, исключение внутренних таблиц, фильтр `has_table_privilege`. |
| SCHEMA-02 | Column metadata includes data type, `udt_name`, nullability, default, primary-key flag and maximum length. | Запрос B: `format_type`, `typname`, `typtype`, `attnotnull`, `pg_get_expr`, `atttypmod - 4`; PK-флаг из запроса C. |
| SCHEMA-03 | Foreign keys map child columns to parent tables/columns, with an automatic human-readable display column. | Запрос D (`unnest(conkey, confkey) WITH ORDINALITY`) проверен; эвристика display column из D-04. |
| SCHEMA-04 | PostgreSQL enums are introspected with all variants for `<select>` rendering. | Запрос P ограничивает pg_enum только типами, реально используемыми колонками browsable-отношений (иначе в граф попадают сотни системных enum-ов). |
| SCHEMA-05 | `/schema/refresh` rebuilds the schema graph safely without a restart. | `refresh_schema()` строит новый граф асинхронно и меняет его под write-lock короткой критической секцией; ошибка сохраняет старый граф (D-05). |
| QUERY-01 | List view paginates with a hard server-side cap on `per_page`. | `PerPage` newtype: default 25, cap 100; `LIMIT/OFFSET` передаются bind-параметрами. |
| QUERY-02 | Sorting is allowlisted against the schema graph; direction is an enum. | `SortDir` enum + `SortKey` резолвится из `ColumnInfo`; имя колонки в SQL берётся из графа, не из запроса (D-07). |
| QUERY-03 | Free-text search runs over configured or string columns with bound `ILIKE`. | Один bind на весь поиск: `("col"::text ILIKE $n OR ...)`; `%`/`_` пользователя экранируются с `ESCAPE`. |
| QUERY-04 | Column filters support the v0.1 operators (eq, contains, gt/lt, is null) with allowlisted columns and operators. | `FilterOp` enum + парсер `filter[col]`/`filter[col][op]`; значение биндится типизированно по `udt_name` (см. Type Mapping). |
| QUERY-05 | Detail view reads one record by primary key, including composite keys. | `PrimaryKey(Vec<String>)` codec + `WHERE "pk1" = $1 AND "pk2" = $2`; составной PK уже возвращается запросом C в правильном порядке. |
| QUERY-06 | Large tables use approximate counts (`pg_class.reltuples`) and a keyset pagination fallback for deep pages. | `reltuples = -1` для view/никогда не анализировавшихся таблиц -> exact COUNT; keyset-предикат с NULL проверен на живой БД. |
| QUERY-07 | No identifier from HTTP reaches SQL without `SchemaGraph` validation, and every value is bound with `QueryBuilder::push_bind()`. | Единственный путь идентификатора: `Route -> graph lookup -> TableInfo/ColumnInfo -> quoted identifier`. Hostile-fixture тесты проверяют, что `users"; DROP TABLE users; --` даёт 404, а не SQL. |
| UI-01 | Askama layout, sidebar navigation, list, detail and form views render server-side. | Askama 0.16.1 проверена пробой: `{% extends %}`/`{% block %}`, `{% for %}`, `{% match %}`, `{% if let %}`, `|safe`, `|urlencode`. Form views по границе фазы (03-CONTEXT) остаются за Phase 4 - см. Open Questions. |
| UI-02 | CSS, vendored Alpine.js and icons are embedded via `rust-embed` and served with correct MIME types. | rust-embed 8.14 + mime_guess 2.0.5 проверены пробой; ассеты обязаны лежать внутри каталога крейта, иначе не попадут в `cargo package`. |
| UI-03 | Alpine `dataTable()` manages search, filters, sort, selection and URL state sync. | CSP-сборка Alpine: вся логика в `Alpine.data('dataTable', ...)`, inline-выражения только простые вызовы методов. |
| UI-04 | Dark/light mode, responsive layouts at 375/768/1024/1440 px, and accessible basics (focus states, 4.5:1 contrast, keyboard operability) are in place. | CSS-токены + `prefers-color-scheme` + `localStorage`; чек-лист ui-ux-pro-max (контраст, focus-visible, 44px, reduced-motion). |
| UI-05 | All UI work is designed through the ui-ux-pro-max skill and recorded in `docs/frontend.md`. | Скилл установлен в этой сессии в `.claude/skills/ui-ux-pro-max` (npx ui-ux-pro-max-cli init, v2.15.0); UI-работа идёт через него, решения записываются в `docs/frontend.md`. |
</phase_requirements>

## Summary

Phase 3 - точка, где панель перестаёт быть HTTP-оболочкой и становится настоящим админом: живая интроспекция PostgreSQL превращается в `SchemaGraph`, граф становится allowlist-ом для всего динамического SQL, а Askama-шаблоны и встроенные ассеты дают read-only браузер таблиц и записей. Исследование опиралось на три источника: исходники уже отгруженного контракта (`crates/sqlx-admin-core`), исходники реальных версий зависимостей из локального cargo-реестра (SQLx 0.9.1, Askama 0.16.1, rust-embed 8.14.0) и пробный крейт `/tmp/opencode/phase3-probe`, который компилируется и проходит 5 тестов против живой PostgreSQL 17 в Docker (Askama-рендеринг, rust-embed + mime_guess, динамическое декодирование `PgRow`, каталоговые запросы, keyset-предикат).

Главные находки, меняющие план: (1) `AdminPanel::handle` сегодня синхронный, а SQLx - асинхронный, поэтому контракт обязан стать `async fn` - это 23 места вызова в core, обоих адаптерах и e2e; (2) оба адаптера пересобирают панель через `AdminPanel::new(self.config().clone()...)` и в Phase 3 молча потеряли бы пул и граф, если не добавить core-метод вроде `with_base_path`; (3) enum-колонки НЕ декодируются как `String` - нужен `::text` cast в SELECT; (4) Askama 0.16 экранирует в числовые сущности (`&#60;`), поэтому тесты не должны искать `&lt;`; (5) `pg_class.reltuples` равен `-1` для view и никогда не анализировавшихся таблиц; (6) row-comparison keyset молча теряет строки с NULL в колонке сортировки; (7) добавление `postgres`-фич SQLx вносит новый дубль `windows-link` (и `getrandom`, если включить TLS) в `cargo deny`, а TLS-вариант тянет `webpki-roots` с лицензией CDLA-Permissive-2.0.

**Primary recommendation:** планировать фазу в таком порядке - (0) зависимости и миграция контракта на async `handle` + `docker-compose.yml` и DB-тестовый помощник; (1) интроспекция и `SchemaGraph`; (2) параметры, query builder, PK-codec, счётчики и keyset; (3) Askama-шаблоны, ассеты, Alpine через ui-ux-pro-max; (4) DB-backed E2E parity и синхронизация документации. Каждый идентификатор, попадающий в SQL, берётся только из графа и цитируется; каждое значение - только через `push_bind`.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Интроспекция каталога PostgreSQL | Core library (`introspect`) | Database | Только core работает с SQLx; адаптеры не видят схему вообще. |
| Allowlist и quoting идентификаторов | Core library | — | Единственная точка безопасности, общая для обоих фреймворков (D-03). |
| Построение динамического SQL (SELECT/WHERE/ORDER/LIMIT) | Core library (`query`) | Database | Один билдер на все read-пути; адаптеры не строят SQL. |
| Парсинг query-параметров | Core library | — | `query_string` уже приходит в core сырым (D-04 Phase 1). |
| Декодирование значений `PgRow` и рендер-модель ячеек | Core library | Database | Тип колонки известен только по каталогу во время выполнения. |
| Рендеринг HTML | Core library (Askama) | Browser (hydration) | SPEC §2: шаблоны только в core. |
| Статические ассеты (CSS/JS/иконки) | Core library (rust-embed + mime_guess) | Browser | Один бинарник, отдача через `Route::Asset`. |
| Интерактивность (поиск, сортировка, URL state, тема) | Browser / Client (Alpine CSP) | Core (начальный HTML) | Alpine исполняется в браузере; сервер отдаёт разметку и данные. |
| Адаптивность и доступность | Browser / Client (CSS) | Core (разметка/токены) | Media queries, focus states, ARIA - в шаблонах и CSS. |
| Срезание base path | Adapters | Core (рендерит ссылки) | Закреплено в Phase 2 (`strip_mount`). |
| Жизненный цикл пула соединений | Embedding app | Core (держит clone `PgPool`) | Приложение создаёт пул; панель его переиспользует. |
| Триггер обновления схемы | Core library | — | `/schema/refresh` - маршрут диспетчера Phase 1. |

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `askama` | 0.16.1 | Compile-time HTML templates в core | SPEC §3 фиксирует `askama = "0.16"`; `Template` derive + автоэкранирование проверены пробой. MSRV 1.88 ≤ 1.94. [VERIFIED: crates.io API + probe] |
| `rust-embed` | 8.14.0 | Встраивание CSS/JS/иконок в бинарник | SPEC §3 фиксирует `rust-embed = "8"`; `get()` + `EmbeddedFile.data` проверены пробой. [VERIFIED: crates.io API + probe] |
| `mime_guess` | 2.0.5 | Content-Type для ассетов | SPEC §3 фиксирует `mime_guess = "2"`; css/js/svg/woff2/octet-stream проверены по исходникам и пробе. [VERIFIED: local crate source + probe] |
| `sqlx` | 0.9.1 | `PgPool`, `QueryBuilder`, `PgRow`, `FromRow` | Уже в workspace; MSRV ровно 1.94. [VERIFIED: crates.io API + local source] |
| `serde_urlencoded` | 0.7.1 | Разбор query-строки в плоские пары | SPEC §3 называет его; `from_str::<Vec<(String, String)>>` сохраняет `filter[status]` как плоский ключ. [VERIFIED: probe] |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| `serde` | 1.0.230 | `Deserialize` для пар ключей, `Serialize` для будущих форм | Когда параметры парсятся в структуры; сейчас достаточно `Vec<(String, String)>`. [VERIFIED: Cargo.lock transitive] |
| `uuid` | 1.x | Декодирование/биндинг UUID PK, FK и фильтров | Каждая UUID-колонка (SPEC §4.3). [CITED: sqlx-postgres types docs] |
| `chrono` | 0.4 | `NaiveDateTime`, `DateTime<Utc>`, `NaiveDate` | timestamp/timestamptz/date фильтры и рендер. [CITED: sqlx-postgres types docs] |
| `rust_decimal` | 1.x | Точное декодирование `numeric` | numeric-колонки и gt/lt-фильтры. [CITED: sqlx-postgres types docs] |
| `tokio` | 1.x (lock: 1.54.2) | Runtime для `#[tokio::test]` и приложения | Только тесты/примеры; core не спавнит задачи. [VERIFIED: Cargo.lock] |
| `alpinejs` / `@alpinejs/csp` | 3.17.6 | Вендоренная интерактивность (CSP-сборка) | `alpinejs` [WARNING: flagged as suspicious - verify before using.] Фронтенд без сборки; файл коммитится в `assets/js/`. |
| `ui-ux-pro-max-cli` | 2.15.0 | Дизайн-воркфлоу (палитра, типографика, чек-лист) | `ui-ux-pro-max-cli` [WARNING: flagged as suspicious - verify before using.] Перед любой UI-задачей (D-16); dev-tooling, не в продуктовой сборке. |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| `pg_catalog` | `information_schema` | `information_schema` не отдаёт варианты enum-ов (только `USER-DEFINED`) и не различает типы; D-02 фиксирует каталог. [VERIFIED: live PG query O] |
| Плоские пары `serde_urlencoded` + ручная валидация | `serde_qs` (структурный парсинг `filter[col][op]`) | `serde_qs` добавляет зависимость и прячет allowlist-логику; плоский разбор - 30 строк, полностью тестируемый. |
| Ручные `FromRow` impl / кортежи | `sqlx` feature `derive` | Derive тянет `sqlx-macros`; ручная реализация на 4 структуры дешевле для дерева зависимостей. |
| `#[tokio::test]` + свой DB-помощник | `#[sqlx::test]` | `sqlx::test` требует фич `macros` + `migrate` и создаёт БД на каждый тест; свой помощник - схема на тест, без новых тяжёлых зависимостей. [CITED: docs.rs/sqlx/0.9.1/attr.test] |
| Рукописный CSS с токенами | Tailwind/PicoCSS | Tailwind запрещён (Node-сборка); дизайн задаёт ui-ux-pro-max, а не CSS-фреймворк. |
| `alpinejs` (обычная сборка) | `@alpinejs/csp` | Обычная сборка требует `unsafe-eval`; CSP-сборка совместима со строгим CSP и требует `Alpine.data()` для всей логики. [CITED: alpinejs.dev/advanced/csp] |

**Installation (workspace dependencies):**

```toml
[workspace.dependencies]
askama = "0.16"
mime_guess = "2"
rust-embed = "8"
serde_urlencoded = "0.7"
uuid = { version = "1", features = ["v4", "serde"] }
chrono = { version = "0.4", features = ["serde"] }
rust_decimal = "1"

# crates/sqlx-admin-core/Cargo.toml
[dependencies]
sqlx = { workspace = true, features = [
    "runtime-tokio", "postgres", "uuid", "chrono", "json", "rust_decimal",
] }
```

```bash
cargo add --package sqlx-admin-core askama rust-embed mime_guess serde_urlencoded uuid chrono rust_decimal
cargo add --package sqlx-admin-core sqlx --features runtime-tokio,postgres,uuid,chrono,json,rust_decimal
```

**Version verification performed this session:**

```text
askama 0.16.1 (MSRV 1.88)     | rust-embed 8.14.0          | mime_guess 2.0.5
sqlx 0.9.1 (MSRV 1.94)        | serde_urlencoded 0.7.1     | form_urlencoded 1.2.3
tokio (workspace lock) 1.54.2 | chrono 0.4.x (будет добавлен) | rust_decimal 1.43.0 (probe)
uuid 1.29.3 (probe)           | serde 1.0.230 (lock)       | node 24.10.0 / npm 11.6.1
alpinejs 3.17.6              | @alpinejs/csp 3.17.6       | ui-ux-pro-max-cli 2.15.0
```

Все Rust-крейты имеют заявленный `rust-version` ≤ 1.94 (askama 1.88, sqlx 1.94), поэтому MSRV-джоба CI не сломается из-за них. [VERIFIED: crates.io API]

## Package Legitimacy Audit

Запускался `gsd-tools query package-legitimacy check` для каждой новой зависимости.

| Package | Registry | Age | Downloads | Source Repo | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| `askama` | crates.io | ~9 лет (2017) | 1.7M/нед | github.com/askama-rs/askama | OK | Approved |
| `rust-embed` | crates.io | ~9 лет (2017) | 2.0M/нед | pyrossh.dev/repos/rust-embed | OK | Approved |
| `mime_guess` | crates.io | ~11 лет (2015) | 9.5M/нед | github.com/abonander/mime_guess | OK | Approved |
| `serde_urlencoded` | crates.io | зрелый | 18.9M/нед | github.com/nox/serde_urlencoded | OK | Approved |
| `form_urlencoded` | crates.io | зрелый | 26.9M/нед | github.com/servo/rust-url | OK | Approved |
| `sqlx` | crates.io | ~7.5 лет (2019) | 5.75M/нед | github.com/launchbadge/sqlx | OK | Approved (Phase 1) |
| `alpinejs` | npm | версия 3.17.6 - 2026-12-01 | 1.2M/нед | github.com/alpinejs/alpine | SUS - `too-new` | Flagged: seam реагирует на дату последней версии, а не на возраст пакета; вендорить только пинованную версию с проверкой содержимого |
| `@alpinejs/csp` | npm | версия 3.17.6 - 2026-12-01 | 159K/нед | github.com/alpinejs/alpine | SUS - `too-new` | Flagged: та же причина; вендорится `dist/cdn.min.js` |
| `ui-ux-pro-max-cli` | npm | последняя версия 2026-08 | 20.5K/нед | нет | SUS - `no-repository` | Flagged: dev-tooling, запускается только через `npx` по прямому указанию AGENTS.md/D-16 |

**Packages removed due to SLOP verdict:** none
**Packages flagged as suspicious (SUS):** `alpinejs`, `@alpinejs/csp`, `ui-ux-pro-max-cli` - planner ставит `checkpoint:human-verify` перед вендорингом/установкой (для Alpine - проверить пинованную версию и её содержимое; для ui-ux-pro-max - это инструмент дизайна, не продуктовая зависимость).

## Architecture Patterns

### System Architecture Diagram

```text
GET /admin/users?page=2&sort=email&dir=desc&q=ada&filter[status]=paid
        │
        ▼
┌───────────────┐  strip_mount(base_path)   ┌──────────────────────────────────────────┐
│ adapter        │ ───────────────────────> │ AdminPanel::handle (async)                │
│ (axum/actix)   │                          │  1. parse_path -> Route::List{table}      │
└───────────────┘                          │  2. graph lookup: table? -> TableInfo     │
        ▲                                   │     unknown table -> 404 (never SQL)      │
        │                                   │  3. parse query params vs graph          │
        │                                   │     bad sort/dir/value -> 400             │
        │                                   │  4. column allowlist -> quoted idents     │
        │                                   │  5. QueryBuilder: SELECT "c1","c2"::text  │
        │                                   │       FROM "public"."users"               │
        │                                   │       WHERE ... ORDER BY ... LIMIT $n     │
        │                                   │       OFFSET $m  (values push_bind)       │
        │                                   │  6. PgRow -> Cell (typed / ::text)        │
        │                                   │  7. Askama view-model -> HTML            │
        │                                   └──────────────┬───────────────────────────┘
        │                                                  │
        ▼                                                  ▼
AdminResponse { status, headers, cookies, body }   PostgreSQL (catalog + data)
        │
        ▼
browser: HTML + /assets/alpine.min.js (CSP build) + /assets/admin.js
         (Alpine.data('dataTable') -> history.replaceState)
```

### Recommended Project Structure

```text
crates/sqlx-admin-core/
├── assets/                     # rust-embed корень (внутри крейта - иначе не попадёт в cargo package)
│   ├── css/admin.css
│   ├── js/alpine.min.js        # @alpinejs/csp cdn-сборка, пинованная, с MIT-заголовком
│   ├── js/admin.js             # Alpine.data('dataTable', ...) и тема
│   └── icons/*.svg
├── templates/                  # Askama (дефолтный каталог крейта)
│   ├── layout.html
│   ├── dashboard.html
│   ├── list.html
│   ├── detail.html
│   └── error.html
├── src/
│   ├── lib.rs
│   ├── config.rs               # + allowed_schemas, search_columns, per_page_cap
│   ├── error.rs                # + Template/Graph ошибки (маппинг в Internal)
│   ├── panel.rs                # + pool, schema, async handle, refresh_schema, with_base_path
│   ├── request.rs
│   ├── response.rs
│   ├── route.rs
│   ├── introspect/             # SCHEMA-01..05
│   │   ├── mod.rs
│   │   ├── schema_graph.rs     # SchemaGraph, TableId, TableInfo, ColumnInfo, ForeignKey, RelationKind
│   │   ├── catalog.rs          # SQL-запросы + row-структуры (ручной FromRow)
│   │   └── refresh.rs
│   ├── query/                  # QUERY-01..07
│   │   ├── mod.rs
│   │   ├── params.rs           # ListParams, FilterOp, SortDir, PerPage, Page
│   │   ├── builder.rs          # SELECT/WHERE/ORDER/LIMIT
│   │   ├── bind.rs             # типизированный парсинг значений под udt_name
│   │   ├── decode.rs           # PgRow -> Cell
│   │   ├── list.rs             # list + count/estimate
│   │   ├── detail.rs           # detail by PK + FK display
│   │   ├── keyset.rs           # deep-page fallback
│   │   └── primary_key.rs      # PrimaryKey(Vec<String>) codec
│   └── ui/
│       ├── mod.rs
│       ├── templates.rs        # view-model структуры + рендер в AdminResponse
│       ├── assets.rs           # rust-embed + mime_guess
│       └── theme.rs            # если нужен серверный рендер темы (по умолчанию - cookie/localStorage)
└── tests/
    ├── contract.rs             # обновляется: async handle
    ├── introspection.rs
    ├── query.rs
    └── ui.rs
```

### Pattern 1: Graph-first identifier resolution (D-03, QUERY-07)

**What:** единственный путь, которым имя из HTTP попадает в SQL: `Route` -> `SchemaGraph` -> `TableInfo`/`ColumnInfo` -> `quote_ident(&graph_owned_name)`. Строка из запроса никогда не передаётся в `push()`.
**When to use:** всегда - для таблиц, схем, колонок, sort, filter-колонок и FK-дисплея.

```rust
/// Квалифицированное имя таблицы, всегда кавыченное: `"public"."users"`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TableId {
    schema: String,
    name: String,
}

impl TableId {
    /// `"schema"."name"` - единственная форма, которую видит SQL.
    #[must_use]
    pub fn quoted(&self) -> String {
        format!("{}.{}", quote_ident(&self.schema), quote_ident(&self.name))
    }
}

/// Double-quotes one identifier, doubling internal quotes (D-03).
#[must_use]
pub fn quote_ident(raw: &str) -> String {
    format!("\"{}\"", raw.replace('"', "\"\""))
}
```

[VERIFIED: PostgreSQL 17 `quote_ident('weird table')` -> `"weird table"`, `quote_ident('col"quote')` -> `"col""quote"`; тот же алгоритм в pattern выше]

```rust
// В диспетчере: имя из URL находит запись графа, дальше идёт только она.
let Some(table) = graph.table(&requested_name) else {
    return Err(AdminError::NotFound { path: format!("/{requested_name}") });
};
let Some(column) = table.column(&sort_name) else {
    return Err(AdminError::BadRequest { message: format!("unknown sort column: {sort_name}") });
};
// ...
builder.push("ORDER BY ").push(column.quoted_name());
```

### Pattern 2: Async dispatcher and panel state (контракт меняется)

**What:** `AdminPanel::handle` становится `async fn`, потому что SQLx-запросы асинхронны; `AdminPanel` хранит `pool: Option<PgPool>` и `schema: Arc<RwLock<SchemaGraph>>`.
**When to use:** всегда; это единственный вход обоих адаптеров.
**Evidence:** текущая сигнатура синхронная [VERIFIED: crates/sqlx-admin-core/src/panel.rs:44] и оба адаптера вызывают её без `.await` [VERIFIED: crates/sqlx-admin-axum/src/lib.rs:87, crates/sqlx-admin-actix/src/lib.rs:97]; всего 23 вызова `handle(` и 14 `AdminPanel::new(` в workspace [VERIFIED: grep].

```rust
pub struct AdminPanel {
    config: AdminConfig,
    pool: Option<PgPool>,
    schema: Arc<RwLock<SchemaGraph>>,
}

impl AdminPanel {
    /// Конфиг без пула: существующие unit-тесты и маршруты без БД продолжают работать.
    #[must_use]
    pub fn new(config: AdminConfig) -> Self { /* empty graph, pool None */ }

    /// Продакшн-конструктор: пул + первичная интроспекция.
    pub async fn connect(config: AdminConfig, pool: PgPool) -> Result<Self, AdminError> { /* ... */ }

    /// Сохраняет пул и граф при смене base path (адаптеры вызывают это вместо AdminPanel::new).
    #[must_use]
    pub fn with_base_path(self, base_path: &str) -> Self { /* ... */ }

    pub async fn handle(&self, request: AdminRequest) -> Result<AdminResponse, AdminError> { /* ... */ }
}
```

**Critical:** оба адаптера сейчас пересобирают панель из одного конфига - `let panel = AdminPanel::new(self.config().clone().base_path(...));` [VERIFIED: crates/sqlx-admin-axum/src/lib.rs:49; crates/sqlx-admin-actix/src/lib.rs:59]. Если это не заменить на `self.with_base_path(...)`, пул и граф будут молча потеряны в адаптерах, при этом core-тесты останутся зелёными - ловится только DB-backed E2E parity.

### Pattern 3: Staged `QueryBuilder` (D-12)

**What:** один модуль собирает SELECT-list, FROM, WHERE, ORDER BY и LIMIT/OFFSET; значения - только `push_bind`.
**When to use:** list, count и detail.

```rust
use sqlx::{Postgres, QueryBuilder};

let mut builder: QueryBuilder<'_, Postgres> = QueryBuilder::new("SELECT ");
let mut separated = builder.separated(", ");
for column in &table.columns {
    separated.push(column.select_expression()); // `"col"` или `"col"::text AS "col"`
}
separated.push_unseparated(" FROM ");
separated.push_unseparated(table.id.quoted());

if !predicates.is_empty() {
    builder.push(" WHERE ");
    let mut where_clause = builder.separated(" AND ");
    for predicate in predicates {
        predicate.push_into(&mut where_clause); // push идентификатор, push_bind значение
    }
}

builder.push(" ORDER BY ").push(sort_column.quoted_name()).push(sort_dir.sql());
builder.push(" LIMIT ").push_bind(limit).push(" OFFSET ").push_bind(offset);
let rows = builder.build().fetch_all(pool).await?;
```

### Pattern 4: Typed cell decoding with a `::text` fallback (SPEC §4.3)

**What:** известные типы декодируются в типизированный `Cell`, остальные (массивы, ranges, inet, money, enum-ы) выбираются как `::text` и декодируются в `String`.
**When to use:** каждая ячейка list/detail.

```rust
// Проверено пробой против PostgreSQL 17: enum-колонка не декодируется как String
// (sqlx возвращает ColumnDecode), а `status::text` - декодируется ("pending").
match raw.type_info().name() {
    "BOOL" => row.try_get::<bool, _>(index).map(Cell::Bool)?,
    "INT2" => row.try_get::<i16, _>(index).map(|v| Cell::Int(i64::from(v)))?,
    "INT4" => row.try_get::<i32, _>(index).map(|v| Cell::Int(i64::from(v)))?,
    "INT8" => row.try_get::<i64, _>(index).map(Cell::Int)?,
    "FLOAT4" => row.try_get::<f32, _>(index).map(|v| Cell::Float(f64::from(v)))?,
    "FLOAT8" => row.try_get::<f64, _>(index).map(Cell::Float)?,
    "NUMERIC" => row.try_get::<rust_decimal::Decimal, _>(index).map(|v| Cell::Numeric(v.to_string()))?,
    "UUID" => row.try_get::<uuid::Uuid, _>(index).map(|v| Cell::Uuid(v.to_string()))?,
    "TIMESTAMP" => row.try_get::<chrono::NaiveDateTime, _>(index).map(|v| Cell::Timestamp(v.to_string()))?,
    "TIMESTAMPTZ" => row.try_get::<chrono::DateTime<chrono::Utc>, _>(index)
        .map(|v| Cell::Timestamp(v.to_rfc3339()))?,
    "JSON" | "JSONB" => row.try_get::<serde_json::Value, _>(index).map(|v| Cell::Json(v.to_string()))?,
    // `::text`-cast колонки (enum, arrays, неизвестные типы) приходят как TEXT.
    _ => row.try_get::<String, _>(index).map(Cell::Text)?,
}
```

[VERIFIED: /tmp/opencode/phase3-probe - тест `enum_column_needs_a_text_cast` проходит на живой БД]

### Pattern 5: Askama view models (UI-01)

**What:** шаблонные структуры - плоские view-model с заимствованными данными; вся логика (что показывать) - в Rust до рендера.
**When to use:** каждое представление.

```rust
#[derive(askama::Template)]
#[template(path = "list.html")]
struct ListPage<'a> {
    title: &'a str,
    base_path: &'a str,
    table: &'a TableInfo,
    columns: &'a [String],
    rows: &'a [Vec<Cell>],
    page: PageState,
}
```

```html
{% extends "layout.html" %}
{% block content %}
<table>
  <caption>{{ table.name }}</caption>
  <thead>
    <tr>{% for column in columns %}<th scope="col">{{ column }}</th>{% endfor %}</tr>
  </thead>
  <tbody>
    {% for row in rows %}
    <tr>{% for cell in row %}<td>{{ cell }}</td>{% endfor %}</tr>
    {% endfor %}
  </tbody>
</table>
{% endblock %}
```

[VERIFIED: /tmp/opencode/phase3-probe - `{% extends %}`, `{% block %}`, `{% for %}`, `{% match %}`, `{% if let %}`, `|safe`, `|urlencode` компилируются и рендерятся]

### Pattern 6: Embedded assets with MIME (UI-02, D-13)

```rust
#[derive(rust_embed::RustEmbed)]
#[folder = "$CARGO_MANIFEST_DIR/assets/"]
pub struct Assets;

fn serve_asset(path: &[String]) -> Result<AdminResponse, AdminError> {
    let joined = path.join("/");
    let Some(asset) = Assets::get(&joined) else {
        return Err(AdminError::NotFound { path: format!("/assets/{joined}") });
    };
    let mime = mime_guess::from_path(&joined).first_or_octet_stream();
    let content_type = if mime.type_() == mime_guess::mime::TEXT {
        format!("{mime}; charset=utf-8")
    } else {
        mime.to_string()
    };
    let mut response = AdminResponse::bytes(http::StatusCode::OK, &content_type, asset.data.into_owned());
    response.headers.insert("X-Content-Type-Options", http::HeaderValue::from_static("nosniff"));
    Ok(response)
}
```

[VERIFIED: probe - `text/css`, `text/javascript`, `image/svg+xml`, `font/woff2`, `application/octet-stream`; `Assets::get` возвращает `EmbeddedFile { data: Cow<[u8]> }`]

### Pattern 7: Alpine CSP component (D-14, UI-03)

```js
document.addEventListener("alpine:init", () => {
  Alpine.data("dataTable", () => ({
    q: "",
    sort: "",
    dir: "asc",
    setSort(column) {
      this.dir = this.sort === column && this.dir === "asc" ? "desc" : "asc";
      this.sort = column;
      this.syncUrl();
    },
    syncUrl() {
      const url = new URL(window.location.href);
      url.searchParams.set("q", this.q);
      url.searchParams.set("sort", this.sort);
      url.searchParams.set("dir", this.dir);
      window.history.replaceState({}, "", url);
    },
  }));
});
```

```html
<div x-data="dataTable">
  <input x-model="q" @input.debounce.300ms="syncUrl()">
  <button type="button" @click="setSort('email')">Email</button>
</div>
```

[CITED: alpinejs.dev/advanced/csp - CSP-сборка поддерживает method calls и простые выражения, но не arrow functions, шаблонные строки, глобалы (`JSON`, `Math`, `console`) и `x-html`; сложная логика обязана жить в `Alpine.data()`]

### Pattern 8: Atomic schema refresh (D-05)

```rust
pub async fn refresh_schema(&self) -> Result<(), AdminError> {
    let pool = self.pool.as_ref().ok_or_else(|| AdminError::Internal {
        message: "no database pool configured".to_owned(),
    })?;
    // Дорогая часть - без удержания блокировки.
    let fresh = introspect(pool, &self.config.allowed_schemas).await?;
    // Короткая критическая секция; poisoned lock - типизированная ошибка, не panic.
    let mut guard = self.schema.write().map_err(|_| AdminError::Internal {
        message: "schema lock poisoned".to_owned(),
    })?;
    *guard = fresh;
    Ok(())
}
```

### Anti-Patterns to Avoid

- **Интерполировать сырое имя даже после «проверки символов»:** allowlist - это граф; в SQL идёт только каноническое имя из `TableInfo`.
- **`{{ db_value|safe }}`:** отключает экранирование Askama для данных БД (XSS). `|safe` допустим только для доверенных фрагментов, собранных в Rust.
- **Декодировать все колонки как `String`:** enum/bytea/arrays падают с `ColumnDecode`.
- **`format!("... WHERE {user_input}")`:** нарушает QUERY-07 и D-12.
- **`as`-касты для page/offset:** запрещены workspace-политикой; только `try_from`/`checked_mul`.
- **Держать `std::sync::RwLock` guard через `.await`:** deadlock/blocking; строить граф до блокировки.
- **Пересобирать `AdminPanel` в адаптере:** теряет пул и граф (см. Pattern 2).
- **`information_schema` для enum-ов:** отдаёт `USER-DEFINED`.
- **Строить ORDER BY из строки запроса:** только из `ColumnInfo`.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| HTML-экранирование | Свой escaper | Askama auto-escaping | Экранирует `" & ' < >` в числовые сущности, включая контекст атрибутов. [VERIFIED: askama-0.16.1/src/html.rs:64] |
| MIME-типы | Свой map расширений | `mime_guess` | Полная база MIME с fallback `application/octet-stream`. |
| Встраивание ассетов | `include_bytes!` на каждый файл | `rust-embed` | Каталог целиком, `iter()`, debug-режим из файловой системы. |
| URL-decoding query | Свой декодер | `serde_urlencoded` / `form_urlencoded` | `+` как пробел, percent-decoding, повторяющиеся ключи. [VERIFIED: probe] |
| Разбор дат/UUID/decimals | Свой парсер | `chrono`, `uuid`, `rust_decimal` | Типизированные ошибки и точность. |
| Метаданные каталога | Свои SQL-эвристики «какая это таблица» | Проверенные каталоговые запросы (ниже) | `relkind`, `attnum`, `ordinality`, `typtype` - проверено на PG 17. |
| Оценка числа строк | `SELECT count(*)` всегда | `pg_class.reltuples` выше порога | COUNT на большой таблице - full scan (D-06). |
| JSON-рендер в шаблоне | Свой pretty-printer | `serde_json::to_string_pretty` в Rust | Шаблон получает готовую строку. |

**Key insight:** в этой фазе вручную пишется только *политика* - allowlist, выбор оператора, форма SQL и модель страницы; всё *механическое* (экранирование, MIME, декодирование, каталог) уже решено крейтами или проверенными запросами.

## Common Pitfalls

### Pitfall 1: Синхронный `handle` не может выполнить асинхронный SQL
**What goes wrong:** `AdminPanel::handle(&self, AdminRequest) -> Result<AdminResponse, AdminError>` не является async, а `PgPool::fetch_all`/`QueryBuilder::build().fetch_all(...)` - асинхронные; попытка `block_on` внутри заблокирует runtime воркеры и может привести к deadlock.
**Why it happens:** контракт Phase 1 проектировался без SQL (D-09).
**How to avoid:** сделать `handle` `async fn`; адаптеры уже находятся в async-функциях и просто добавят `.await`; e2e-тесты становятся `#[tokio::test]`, `core_response` - async. Всего 23 вызова `handle(` и 14 `AdminPanel::new(` в workspace.
**Warning signs:** компилятор ругается на `.await` в не-async функции или появился `tokio::runtime::Handle::block_on`.

### Pitfall 2: Адаптер молча теряет пул и граф
**What goes wrong:** `into_axum_router`/`into_actix_scope` пересоздают панель из конфига: `AdminPanel::new(self.config().clone().base_path(...))`. После добавления `pool` и `schema` они будут отброшены, и все DB-маршруты через адаптер вернут ошибку, хотя core-тесты зелёные.
**Why it happens:** Phase 2 не знала о будущем состоянии панели.
**How to avoid:** добавить в core `AdminPanel::with_base_path(self, &str) -> Self` (или `config_mut`), адаптеры вызывают его; DB-backed parity-тест в e2e обязателен.
**Warning signs:** адаптерный тест `/users` даёт 500/404, а прямой `handle` - 200.

### Pitfall 3: Enum-колонка не декодируется как `String`
**What goes wrong:** `row.try_get::<String, _>(i)` на колонке типа `order_status` возвращает `Error::ColumnDecode` (mismatched types), потому что `String::compatible` не совпадает с custom enum типом.
**Why it happens:** SQLx проверяет совместимость типов; enum - отдельный `PgTypeInfo`.
**How to avoid:** в SELECT-list для enum-колонок (и любых не входящих в матрицу) ставить `"col"::text AS "col"` и декодировать как `String`; вариант enum-а искать в `graph.enums[udt_name]`.
**Warning signs:** detail/lists падают только на таблицах с enum-колонкой. [VERIFIED: probe test `enum_column_needs_a_text_cast`]

### Pitfall 4: Тесты экранирования ищут `&lt;`
**What goes wrong:** Askama 0.16 экранирует в десятичные числовые сущности: `<script>` -> `&#60;script&#62;`; ассерт `html.contains("&lt;script&gt;")` падает, хотя экранирование работает.
**Why it happens:** escaper в 0.16 пишет `&#NN;`, а не именованные сущности.
**How to avoid:** проверять отсутствие сырого `<script>` и наличие числовой формы, либо сравнивать `askama::filters::escape`-выход.
**Warning signs:** «безопасный» тест красный, а HTML в отчёте выглядит экранированным. [VERIFIED: probe + askama-0.16.1/src/html.rs:113-116]

### Pitfall 5: rust-embed в debug читает с диска относительно cwd
**What goes wrong:** в debug-сборке без `debug-embed` файлы читаются из файловой системы относительно рабочего каталога процесса; `cargo test -p sqlx-admin-e2e` запускается из `crates/sqlx-admin-e2e`, и относительный путь `assets/` не находит файлы.
**Why it happens:** так документировано в rust-embed README.
**How to avoid:** либо `folder = "$CARGO_MANIFEST_DIR/assets/"` + feature `interpolate-folder-path`, либо feature `debug-embed` в dev/test. Первый вариант тянет `shellexpand -> dirs -> option-ext` (MPL-2.0) - нужна либо лицензия в deny.toml, либо второй вариант.
**Warning signals:** `Assets::get` возвращает `None` только в тестах другого крейта.

### Pitfall 6: Ассеты и шаблоны вне каталога крейта не публикуются
**What goes wrong:** `cargo package` включает только файлы внутри каталога крейта; `assets/` в корне workspace (как нарисовано в SPEC §3) не попадёт в `.crate`, и `rust-embed`/Askama сломаются при сборке из crates.io.
**Why it happens:** ограничение упаковки Cargo.
**How to avoid:** держать `crates/sqlx-admin-core/assets/` и `crates/sqlx-admin-core/templates/`; зафиксировать отклонение от буквального SPEC §3 в PR/доке.
**Warning signs:** `cargo package -p sqlx-admin-core --list` не содержит assets/templates.

### Pitfall 7: `pg_class.reltuples` равен `-1`
**What goes wrong:** для view, materialized view без analyze, партиционированных родителей и никогда не анализировавшихся таблиц `reltuples = -1`; показ «-1 строк» или сравнение `> 100_000` на отрицательном числе ломает логику.
**Why it happens:** PostgreSQL не хранит оценку, пока нет статистики.
**How to avoid:** `estimated_rows: Option<u64>` - `None` при `< 0`; `None` -> exact COUNT. [VERIFIED: live PG 17 - `active_users` и `fresh_table` дали -1]

### Pitfall 8: Row-comparison keyset молча теряет NULL-строки
**What goes wrong:** `WHERE (sort_col, pk) > ($1, $2)` отбрасывает строки, у которых `sort_col IS NULL`, потому что сравнение строк с NULL даёт unknown.
**Why it happens:** семантика row comparison в SQL.
**How to avoid:** трёхветочный предикат с `NULLS LAST` (проверен на живой БД) либо keyset только по NOT NULL PK-колонкам:
```sql
WHERE (
    ($1 IS NOT NULL AND (sort_col > $1 OR (sort_col = $1 AND pk > $2) OR sort_col IS NULL))
 OR ($1 IS NULL AND sort_col IS NULL AND pk > $2)
)
ORDER BY sort_col ASC NULLS LAST, pk ASC
```
**Warning signs:** на странице «после» пропадают записи с NULL в сортируемой колонке. [VERIFIED: live PG 17 - tuple-форма вернула 2 строки, трёхветочная - все 4]

### Pitfall 9: Workspace lints ломают наивную математику страниц
**What goes wrong:** `page * per_page`, `u32 as i64`, `row[0]`, `&sql[..n]` не компилируются: `arithmetic_side_effects`, `as_conversions`, `indexing_slicing`, `string_slice` - deny [VERIFIED: Cargo.toml:77-80].
**Why it happens:** строгая политика Phase 1.
**How to avoid:** `checked_mul`/`saturating_mul`, `i64::try_from(u64)` с `map_err` в 400, `row.try_get(i)`/итераторы вместо индексов, `strip_prefix` вместо среза.
**Warning signs:** clippy-ошибки в новом коде.

### Pitfall 10: Новые дубли и лицензии в `cargo deny`
**What goes wrong:** с `postgres`-фичами SQLx появляется второй `windows-link` (в текущем workspace lock только 0.2.1, в пробе с новыми фичами - 0.2.1 и 0.101.0) -> `multiple-versions = "deny"` краснеет; при включении `tls-rustls` добавляются `getrandom` 0.2/0.4 и `webpki-roots` (CDLA-Permissive-2.0); при `interpolate-folder-path` - `option-ext` (MPL-2.0).
**Why it happens:** графы зависимостей sqlx/rustls/rust-embed.
**How to avoid:** задокументированные `skip` для `windows-link` (и `getrandom` при TLS); добавить `CDLA-Permissive-2.0` в allow-list с обоснованием (или выбрать `tls-rustls-ring-native-roots`); избегать `interpolate-folder-path` либо разрешить MPL-2.0. [VERIFIED: cargo-deny 0.22.3 на пробе]

### Pitfall 11: Новые `.sql` файлы линтуются `sqlfluff`
**What goes wrong:** фикстуры и миграционные скрипты падают на `capitalisation.keywords = upper`, `identifiers = lower`, длине строки 120.
**Why it happens:** `.sqlfluff` уже в репозитории и применяется ко всем SQL-файлам.
**How to avoid:** писать SQL в стиле конфига или добавлять исключения с обоснованием; прогнать `sqlfluff lint` до коммита. [VERIFIED: .sqlfluff]

### Pitfall 12: CSS/JS внутри крейта не покрыты текущими lint-глобами
**What goes wrong:** `stylelint` в `scripts/lint.sh` смотрит только `docs/assets/css/**`, `htmlhint` - только `docs/_layouts`; новые `crates/sqlx-admin-core/assets/**` не проверяются, а вендоренный `alpine.min.js` наоборот сломает `eslint`/`typos`, если его не игнорировать.
**Why it happens:** конфиги писались до появления продуктового фронтенда.
**How to avoid:** расширить glob-ы в `scripts/lint.sh`/`package.json` и добавить ignore для вендоренного файла в `eslint.config.mjs` и `_typos.toml` (AGENTS.md: новый тип файлов -> конфиг в том же изменении).
**Warning signs:** `npm run lint` зелёный, а новый CSS никем не проверен; или `eslint` падает на minified-файле.

### Pitfall 13: View без первичного ключа ломает detail-маршрут
**What goes wrong:** `active_users` - view, PK у неё нет; `/{table}/{pk}` не может построить WHERE, а в списке ссылка на запись ведёт в 400/404.
**Why it happens:** PK существует только у таблиц.
**How to avoid:** `TableInfo.primary_key` может быть пустым; для пустого PK не рендерить ссылки на detail и возвращать типизированную 400 «view has no primary key» на прямой URL. [VERIFIED: live PG - у view нет строк в запросе C]

### Pitfall 14: Одно имя таблицы в нескольких схемах
**What goes wrong:** URL `/{table}` не содержит схему; при `allowed_schemas = ["public", "tenant"]` и двух `users` неясно, какую открывать.
**Why it happens:** `Route::List { table: String }` - только имя [VERIFIED: route.rs:20-24].
**How to avoid:** для v0.1 задокументировать порядок разрешения (первая схема из allowlist) либо требовать `schema.table` в сегменте; тест на детерминированный выбор. По умолчанию `["public"]` конфликт невозможен.

### Pitfall 15: `ILIKE` с пользовательскими `%`/`_`
**What goes wrong:** `?q=100%` превращается в wildcard и матчит всё; это не инъекция, но неверная фильтрация и потенциальное раскрытие.
**Why it happens:** `%`/`_` - метасимволы LIKE.
**How to avoid:** экранировать `%`, `_`, `\` в значении и добавлять `ESCAPE '\'` к предикату; знать, что `ILIKE` работает по локали.

### Pitfall 16: Poisoned `RwLock`
**What goes wrong:** `.read().unwrap()` паникует после паники другого потока; workspace запрещает `unwrap`, но и `expect` запрещён.
**Why it happens:** `std::sync::RwLock` poisoning.
**How to avoid:** `map_err(|_| AdminError::Internal { ... })` в каждом доступе; никакой guard через `.await`.

### Pitfall 17: `missing_docs` на публичных полях `SchemaGraph`
**What goes wrong:** `#![warn(missing_docs)]` + `-D warnings` требуют документацию на каждое pub-поле и вариант.
**How to avoid:** документировать по мере написания; шаблонные структуры держать `pub(crate)`.

## Code Examples

Все SQL-примеры ниже выполнены на живой PostgreSQL 17 (fixture: `organizations`, `users` с enum/FK, `orders` с составным PK, view `active_users`, materialized view `user_counts`, `_sqlx_migrations`, `_admin_audit_logs`, таблица `"weird table"` с колонками `"select"` и `"col""quote"`, партиционированная `measurements`, домен/массивы/ranges).

### A. Отношения (SCHEMA-01)

```sql
SELECT n.nspname AS schema_name, c.relname AS table_name, c.relkind::text AS relkind,
       c.reltuples::bigint AS estimated_rows
FROM pg_class c
JOIN pg_namespace n ON n.oid = c.relnamespace
WHERE c.relkind IN ('r', 'p', 'v', 'm', 'f')
  AND NOT c.relispartition
  AND n.nspname = ANY ($1)
  AND NOT (c.relname = ANY ($2))
  AND has_table_privilege(c.oid, 'SELECT')
ORDER BY n.nspname, c.relname;
```

`$1` - allowed schemas (`text[]`), `$2` - исключения (`_sqlx_migrations`, `_admin_audit_logs`). `relkind` фильтрует обычные/партиционированные таблицы, view, materialized view и foreign tables; `NOT relispartition` прячет дочерние партиции (иначе данные дублируются: проверено - без фильтра видны обе, с фильтром только родитель `measurements`); `has_table_privilege` прячет таблицы, к которым у роли нет SELECT.

### B. Колонки (SCHEMA-02)

```sql
SELECT n.nspname AS schema_name, c.relname AS table_name, a.attname AS column_name,
       a.attnum::int AS ordinal,
       format_type(a.atttypid, a.atttypmod) AS data_type,
       t.typname AS udt_name,
       t.typtype::text AS type_kind,
       NOT a.attnotnull AS is_nullable,
       pg_get_expr(d.adbin, d.adrelid) AS column_default,
       CASE WHEN a.atttypmod > 0 AND t.typname IN ('bpchar', 'varchar')
            THEN a.atttypmod - 4 END AS max_length
FROM pg_attribute a
JOIN pg_class c ON c.oid = a.attrelid
JOIN pg_namespace n ON n.oid = c.relnamespace
JOIN pg_type t ON t.oid = a.atttypid
LEFT JOIN pg_attrdef d ON d.adrelid = a.attrelid AND d.adnum = a.attnum
WHERE a.attnum > 0 AND NOT a.attisdropped
  AND c.relkind IN ('r', 'p', 'v', 'm', 'f')
  AND NOT c.relispartition
  AND n.nspname = ANY ($1)
  AND NOT (c.relname = ANY ($2))
ORDER BY n.nspname, c.relname, a.attnum;
```

`format_type` даёт читаемый тип (`character varying(64)`, `timestamp with time zone`, `order_status` для enum-а), `typname` - `udt_name` (`varchar`, `timestamptz`, `order_status`, `_int4` для массивов), `typtype` - `b` (base), `e` (enum), `d` (domain), `r` (range). `atttypmod - 4` для `varchar(64)` даёт 64. [VERIFIED: live PG 17]

### C. Первичные ключи (порядок составного ключа)

```sql
SELECT n.nspname AS schema_name, c.relname AS table_name, a.attname AS column_name,
       k.ord::int AS ordinal
FROM pg_constraint con
JOIN pg_class c ON c.oid = con.conrelid
JOIN pg_namespace n ON n.oid = c.relnamespace
CROSS JOIN LATERAL unnest(con.conkey) WITH ORDINALITY AS k(attnum, ord)
JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum = k.attnum
WHERE con.contype = 'p'
  AND n.nspname = ANY ($1)
  AND NOT (c.relname = ANY ($2))
ORDER BY n.nspname, c.relname, k.ord;
```

`orders` вернул `org_id` (ord 1), `order_no` (ord 2) - порядок PK сохраняется через `ordinality`. [VERIFIED: live PG 17]

### D. Внешние ключи (SCHEMA-03)

```sql
SELECT n.nspname AS schema_name, c.relname AS table_name, a.attname AS column_name,
       parent_ns.nspname AS parent_schema, pc.relname AS parent_table, pa.attname AS parent_column,
       con.conname AS constraint_name, k.ord::int AS ordinal
FROM pg_constraint con
JOIN pg_class c ON c.oid = con.conrelid
JOIN pg_namespace n ON n.oid = c.relnamespace
JOIN pg_class pc ON pc.oid = con.confrelid
JOIN pg_namespace parent_ns ON parent_ns.oid = pc.relnamespace
CROSS JOIN LATERAL unnest(con.conkey, con.confkey) WITH ORDINALITY
     AS k(attnum, parent_attnum, ord)
JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum = k.attnum
JOIN pg_attribute pa ON pa.attrelid = pc.oid AND pa.attnum = k.parent_attnum
WHERE con.contype = 'f'
ORDER BY n.nspname, c.relname, con.conname, k.ord;
```

Многоколоночный `unnest(conkey, confkey)` выравнивает дочернюю и родительскую колонки по позиции - составные FK обрабатываются без индексации массивов в Rust. [VERIFIED: live PG 17]

### E. Enum-ы, реально используемые browsable-колонками (SCHEMA-04)

```sql
SELECT DISTINCT t.typname AS enum_name, e.enumlabel AS variant,
       e.enumsortorder::float8 AS sort_order
FROM pg_attribute a
JOIN pg_class c ON c.oid = a.attrelid
JOIN pg_namespace n ON n.oid = c.relnamespace
JOIN pg_type t ON t.oid = a.atttypid
JOIN pg_enum e ON e.enumtypid = t.oid
WHERE a.attnum > 0 AND NOT a.attisdropped
  AND c.relkind IN ('r', 'p', 'v', 'm', 'f')
  AND n.nspname = ANY ($1)
  AND NOT (c.relname = ANY ($2))
ORDER BY enum_name, sort_order;
```

Без join-а на колонки запрос вернёт сотни enum-ов из `pg_catalog`; с join-ом - только `order_status` с четырьмя вариантами. [VERIFIED: live PG 17]

### F. Матрица типов v0.1 (декодирование / биндинг / рендер)

| `udt_name` | Rust decode | Bind из строки | Рендер |
|------------|-------------|----------------|--------|
| `bool` | `bool` | `true/false/1/0` | checkbox-состояние |
| `int2`/`int4`/`int8` | `i16`/`i32`/`i64` | `i64` + `try_from` под нужный тип | число |
| `float4`/`float8` | `f32`/`f64` | `f64` | число |
| `numeric` | `rust_decimal::Decimal` | `Decimal::from_str` | строка (точность) |
| `uuid` | `uuid::Uuid` | `Uuid::parse_str` | строка (FK -> ссылка) |
| `text`/`varchar`/`bpchar`/`name`/`citext` | `String` | как есть | текст (экранируется Askama) |
| `date` | `chrono::NaiveDate` | `NaiveDate::parse_from_str` | ISO |
| `timestamp` | `chrono::NaiveDateTime` | parse | ISO |
| `timestamptz` | `chrono::DateTime<Utc>` | parse | RFC3339 |
| `time` | `chrono::NaiveTime` | parse | ISO |
| `json`/`jsonb` | `serde_json::Value` | `serde_json::from_str` | pretty JSON |
| `bytea` | `Vec<u8>` | hex/escape | `\x...` или «N bytes» |
| enum (`typtype = 'e'`) | `String` через `::text` | `String` + `$n::"enum_name"` | badge варианта |
| arrays (`_int4`, ...), `inet`, `money`, ranges, домены, прочее | `String` через `::text` | `String` + `"col"::text = $n` | текст |

Неизвестный/неподдерживаемый тип никогда не валит страницу: SELECT-list ставит `::text`, декодер читает `String`. [CITED: sqlx-postgres-0.9.1/src/types/mod.rs type table; VERIFIED: probe]

### G. Разбор query-параметров (QUERY-01..04)

```text
?page=1&per_page=25&sort=created_at&dir=desc&q=search_term&filter[status]=active&filter[email][contains]=acme
```

```rust
// Плоские пары: скобки сохраняются как часть ключа (проверено пробой).
let pairs = serde_urlencoded::from_str::<Vec<(String, String)>>(raw)?;
for (key, value) in pairs {
    match key.as_str() {
        "page" => page = Page::parse(&value)?,          // 1-based, 0/мусор -> 400
        "per_page" => per_page = PerPage::parse(&value)?, // 0/мусор -> 400, >100 -> 100
        "sort" => sort = Some(value),
        "dir" => dir = SortDir::parse(&value)?,          // asc|desc, иначе 400
        "q" => search = Some(value),
        key if key.starts_with("filter[") => {
            let inner = key.strip_prefix("filter[").and_then(|k| k.strip_suffix(']'))
                .ok_or_else(|| AdminError::BadRequest { message: format!("malformed filter: {key}") })?;
            let (column, op) = inner.split_once("][")
                .map_or((inner, FilterOp::Eq), |(c, o)| (c, FilterOp::parse(o)?));
            filters.push(FilterRequest::new(column, op, value)?);
        }
        _ => {} // неизвестные параметры игнорируются (документируется)
    }
}
```

### H. Минимальный PK-codec (D-10)

```rust
/// Phase 3 stopgap: components joined by `~`, with `%` and `~` escaped in-band
/// so the value round-trips through the already-decoded path segment.
pub struct PrimaryKey(Vec<String>);

impl PrimaryKey {
    #[must_use]
    pub fn encode(&self) -> String {
        self.0.iter()
            .map(|part| part.replace('%', "%25").replace('~', "%7E"))
            .collect::<Vec<_>>()
            .join("~")
    }

    pub fn decode(raw: &str) -> Result<Self, AdminError> {
        raw.split('~').map(|part| {
            let unescaped = part.replace("%7E", "~").replace("%25", "%");
            Ok(unescaped)
        }).collect::<Result<Vec<_>, AdminError>>().map(Self)
    }
}
```

Порядок замен в `decode` важен (сначала `%7E`, потом `%25`), иначе `%257E` превратится в `~` дважды. Phase 4 заменяет кодек на property-tested.

### I. Счётчики и режимы страницы (QUERY-06, D-06, D-11)

```rust
pub enum Count { Exact(u64), Approximate(u64), Unknown }

pub enum PageMode { Offset, Keyset, OffsetDeep }

// Сначала оценка, потом точный COUNT только когда она мала или неизвестна.
let count = match table.estimated_rows {
    Some(estimate) if estimate > 100_000 => Count::Approximate(estimate),
    _ => Count::Exact(exact_count(pool, /* те же WHERE */).await?),
};

// D-11: глубокая страница переключается на keyset.
let deep = page.get().saturating_mul(u64::from(per_page.get())) > 10_000;
let mode = match (deep, after.is_some()) {
    (false, _) => PageMode::Offset,
    (true, true) => PageMode::Keyset,
    (true, false) => PageMode::OffsetDeep,
};
```

### J. Detail по PK + FK display (QUERY-05, SCHEMA-03)

```sql
-- Основная строка: все колонки, enum/прочее через ::text.
SELECT "id", "email"::text, "status"::text, "org_id"
FROM "public"."users"
WHERE "id" = $1
LIMIT 1;

-- Для каждого FK - отдельный маленький запрос к родителю (колонки из графа).
SELECT "name" FROM "public"."organizations" WHERE "id" = $1 LIMIT 1;
```

Отдельные запросы вместо JOIN-а: FK-дисплей-колонка может совпасть по имени с колонкой ребёнка, а N+1 здесь ограничен числом FK на странице (обычно 1-5), зато нет коллизий алиасов и проще quoting. [VERIFIED: обе формы запросов работают на живой БД]

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| `askama` 0.12/0.14 API (`askama_escape`, один крейт) | `askama` 0.16.1: `askama_macros`, `filter_fn`, features `config/derive/std/urlencode` | 2025-2026 (новые мейнтейнеры askama-rs) | Старые туториалы про `askama_escape` неприменимы; экранирование встроено (проверено). |
| `sqlx::postgres::types::Type` (enum) | `PgTypeInfo` + `TypeInfo::name()` (строки вида `"INT4"`, имя enum-типа) | SQLx 0.9 | Матчить типы по `name()`/`kind()`, `Type` больше не публичен. |
| Alpine.js обычная сборка | `@alpinejs/csp` 3.17.6 | Alpine v3 | Строгий CSP без `unsafe-eval`; вся логика в `Alpine.data()`. |
| `sqlx::query!` compile-time checks | `QueryBuilder` + runtime `PgRow` extraction | всегда для динамических таблиц | Компилятор не проверяет SQL - тесты обязательны. |
| Row-comparison keyset `(a,b) > ($1,$2)` | Трёхветочный NULL-aware предикат | - | Корректность при NULL в сортируемой колонке. |
| `http` 0.2 внутри Actix | `http` 1.x в core, конвертация на границе адаптера | Phase 2 | Зафиксировано в 02-VERIFICATION. |

**Deprecated/outdated:**
- `askama_escape` как отдельный крейт - удалён; экранирование в `askama` 0.16.
- Примеры SQLx 0.8 с `Type::NAME` - не компилируются на 0.9.
- `interpolate-folder-path` без лицензионного решения - тянет MPL-2.0.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | `AdminPanel::handle` станет `async fn` (единственный способ выполнить SQLx-запросы из core). | Pattern 2, Pitfall 1 | Если контракт должен остаться sync, придётся городить block_on/каналы - сложнее и опаснее; нужно подтверждение мейнтейнера. |
| A2 | `AdminPanel::new(config)` остаётся sync-конструктором без пула, а продакшн-путь - `connect(config, pool).await`; адаптеры перейдут на `with_base_path`. | Pattern 2 | Если `new` станет async/обязательно с пулом, придётся переписать 14 мест и e2e без БД. |
| A3 | Ассеты и шаблоны живут внутри `crates/sqlx-admin-core/`, а не в корневом `assets/` (отклонение от буквального SPEC §3). | Pitfall 6 | Если оставить корневой `assets/`, публикуемый `.crate` будет без ассетов. |
| A4 | `per_page` > 100 клампится до 100, а `0`/мусор - 400. | Code Examples G | Если нужен 400 на >100, меняется один тест. |
| A5 | Глубокая страница без курсора (`?page=500`) остаётся OFFSET-режимом без COUNT; keyset включается при наличии `after`-курсора. | Code Examples I | D-11 буквально требует «fallback when page*per_page > 10000»; если имелся в виду принудительный seek - нужен дополнительный seek-запрос. |
| A6 | Detail для view/таблицы без PK недоступен (типизированная 400), список работает. | Pitfall 13 | Можно вместо 400 отдавать detail по первой колонке - но это не PK. |
| A7 | UI-01 «form views» в Phase 3 не реализуются (граница фазы: формы - Phase 4); `/new` остаётся 501. | Phase Requirements UI-01 | Если UI-01 должен закрыться формой-заглушкой, добавится read-only form template. |
| A8 | TLS-фича SQLx (`tls-rustls`) включается в этой фазе (продукт должен подключаться к удалённой БД), с добавлением `CDLA-Permissive-2.0` в allow-list deny. | Standard Stack / Pitfall 10 | Если TLS отложить, демо/тесты работают на localhost, но продукт не готов к реальному деплою. |
| A9 | `sqlx::test` не используется; вместо него - свой `#[tokio::test]` DB-помощник с уникальной схемой на тест. | Validation Architecture | Если выбрать `sqlx::test`, добавляются фичи `macros`+`migrate` и их дерево. |
| A10 | Enum-ы собираются только те, что реально используются browsable-колонками. | Code Examples E | Если нужны «все enum-ы схемы», запрос расширится фильтром по nspname. |
| A11 | Дочери партиций скрываются (`NOT relispartition`). | Code Examples A | Иначе данные показываются дважды (родитель + партиция). |
| A12 | Materialized views и foreign tables тоже browsable (`relkind m/f`). | Code Examples A | Можно ограничиться `r,p,v`. |

## Open Questions (RESOLVED)

All five questions are resolved (auto mode; resolutions recorded inline):

| # | Resolution |
|---|------------|
| 1 | Accept the breaking change: `AdminPanel::handle` becomes `async fn`; `AdminPanel::new` stays config-only with `connect(config, pool)` / `with_base_path` helpers so adapters cannot silently drop the pool or graph. Migrate all 23 `handle(` call sites and the adapters. |
| 2 | Deep-page rule: when `page * per_page > 10_000`, take one `OFFSET` anchor probe (`LIMIT 1`) at the page boundary and scan with a NULL-safe three-branch keyset predicate from that anchor; the response states the mode. Exact COUNT is not run in this mode (the `reltuples` estimate is shown). |
| 3 | TLS stays off in this phase: enable `sqlx` features `runtime-tokio` + `postgres` only; add TLS (and its license entry) in the phase that first needs a remote database. Local/ephemeral PostgreSQL needs none. |
| 4 | `per_page` above the cap is clamped to 100 (never rejected); "form views" in UI-01 is a Phase 4 boundary item and is not built here. |
| 5 | `ui-ux-pro-max` is installed in this session (`.claude/skills/ui-ux-pro-max`, v2.15.0); no install task is needed, but all UI work must go through it and its outcome recorded in `docs/frontend.md` (user instruction + UI-05). |


1. **Async-миграция `handle`**
   - What we know: SQLx асинхронен; 23 вызова `handle(` и 14 `AdminPanel::new(` в workspace.
   - What's unclear: готов ли мейнтейнер к ломающему изменению публичного контракта (CORE-01/D-11 Phase 1).
   - Recommendation: принять `async fn handle`; сделать миграцию отдельным первым планом фазы (механически, без нового поведения), чтобы последующие планы писались на новом контракте.

2. **Семантика keyset при прямом переходе на глубокую страницу**
   - What we know: D-11 требует keyset при `page * per_page > 10 000`; без курсора keyset-позиция неизвестна.
   - What's unclear: считать ли `?page=500` ошибкой, OFFSET-режимом или вынужденным seek.
   - Recommendation: OFFSET без COUNT для прямого перехода, keyset для дальнейшей навигации (курсор в ссылках «next/prev»); ответ помечает режим. Нужно подтверждение мейнтейнера на буквальное прочтение D-11.

3. **TLS-фича и лицензия CDLA-Permissive-2.0**
   - What we know: `tls-rustls` -> `webpki-roots` (CDLA-Permissive-2.0); без TLS cargo deny чист.
   - What's unclear: политика мейнтейнера на добавление лицензии в allow-list.
   - Recommendation: добавить с обоснованием (permissive data license), либо выбрать `tls-rustls-ring-native-roots`.

4. **Путь к ассетам: `$CARGO_MANIFEST_DIR` vs относительный**
   - What we know: `$CARGO_MANIFEST_DIR` требует `interpolate-folder-path` (MPL-2.0 `option-ext`); относительный путь в debug зависит от cwd.
   - Recommendation: относительный `assets/` + `debug-embed` для dev/test, без новой лицензии.

5. **`per_page` за пределами cap**
   - Recommendation: clamp (D-06 «hard cap»), тест на `per_page=1000`.

6. **Форма view-заглушки `/new`**
   - Recommendation: оставить 501 до Phase 4; в VERIFICATION отметить перенос части UI-01.

7. **UI-01 «form views»**
   - Recommendation: см. п. 6; зафиксировать явно в плане и в 03-VERIFICATION.

8. **Конфиг маскирования**
   - What we know: 03-CONTEXT упоминает masking config как точку расширения `config.rs`.
   - Recommendation: не добавлять мёртвый конфиг в Phase 3; SEC-04 реализуется в Phase 5.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust stable | build/test/clippy | ✓ | 1.98.0 | — |
| Rust 1.94.0 toolchain | MSRV check | ✗ | — | CI `msrv` job; `rustup toolchain install 1.94.0` локально |
| Docker | эфемерный PostgreSQL | ✓ | 29.1.3 | — |
| `postgres:17` image | тесты/интроспекция | ✓ | 17 (pulled) | `postgres:16`/`18` уже локально |
| `psql` client | ручная проверка SQL | ✗ | — | `docker exec -i <container> psql` |
| `sqlx-cli` | миграции/offline data | ✗ | — | не нужен: запросы runtime, без `query!` |
| Node.js + npm | ui-ux-pro-max, линтеры | ✓ | node 24 / npm 11 | — |
| `ui-ux-pro-max` skill | UI-05, D-16 | ✗ (не установлен) | — | `npx -y ui-ux-pro-max-cli init` (пакет 2.15.0 доступен) |
| `cargo-deny` / `cargo-audit` | локальная проверка | только `/tmp/opencode/bin` | 0.22.3 / 0.23.0 | CI ставит их через `taiki-e/install-action` |
| Браузер | ручная a11y/responsive проверка | ✓ | Chrome/Firefox | нет автоматизации (Playwright не установлен) |
| graphify graph | контекст кодовой базы | ✗ | — | нет графа в `.planning/graphs/` - пропущено |

**Missing dependencies with no fallback:**
- `ui-ux-pro-max` skill: обязателен по D-16/UI-05; устанавливается через npx (сеть доступна). План обязан включить установку и checkpoint.

**Missing dependencies with fallback:**
- 1.94 toolchain (CI), psql (docker exec), sqlx-cli (не нужен), cargo-deny/audit (CI), browser automation (ручной чек-лист).

## Project Constraints (from AGENTS.md)

Директивы `AGENTS.md` имеют ту же силу, что и locked decisions; план и код обязаны им соответствовать.

- **Zero-panic library code.** Никаких `.unwrap()`/`.expect()` вне тестов и примеров; ошибки через `AdminError` (`thiserror`) в core.
- **Framework separation.** `sqlx-admin-core` никогда не зависит от `axum`/`actix-web` (включая dev-dependencies); адаптеры < 500 LOC и только переводят запрос/ответ.
- **SQL injection prevention.** Каждая таблица, колонка, sort-поле и оператор фильтра из HTTP валидируются по `SchemaGraph`, цитируются как идентификаторы, значения биндятся через `QueryBuilder::push_bind()`. Никакой интерполяции пользовательского ввода.
- **Templates and assets in core.** HTML через Askama, CSS/Alpine/иконки через `rust-embed`; продуктовая сборка не зависит от Node.js.
- **Toolchain.** Rust 1.94+ / edition 2024; `cargo fmt`, `cargo clippy -D warnings`, `cargo test` обязаны проходить.
- **Dual-framework verification.** Одинаковый E2E HTTP-набор против Axum и Actix-web до объявления майлстоуна завершённым.
- `[lints] workspace = true` в каждом крейте; исправлять причину линта, а не подавлять; новый тип файлов/каталогов -> конфиг и `scripts/lint.sh` в том же изменении.
- **Documentation contract.** При добавлении крейта, фичи, конфиг-опции, маршрута, security-контроля или зависимости обновляются README, оба `llms.txt` и соответствующая страница `docs/` в том же PR.
- **UI work** - только через `ui-ux-pro-max`; durable design decisions записываются в `docs/frontend.md`.
- Публичные элементы документируются (`missing_docs` + `-D warnings`); ошибки типизированные, не строки; шаблоны только в core, адаптеры не содержат HTML-литералов.
- Unit-тесты рядом с модулем, интеграционные - в `tests/`.
- Тесты с PostgreSQL используют эфемерную БД (docker compose или `sqlx::test`), никогда реальную dev-базу; никакой сети сверх PostgreSQL.
- Никогда не коммитить секреты, `.env`, дампы; имена таблиц/колонок из HTTP считать враждебными до allowlist.
- Изменения query building/CSRF/masking/audit logging ревьюятся особенно тщательно, `docs/security.md` обновляется в том же PR.
- Conventional Commits, атомарные коммиты, документация вместе с кодом.

## Validation Architecture

`workflow.nyquist_validation` включён в `.planning/config.json` (строка 27), поэтому секция обязательна.

### Test Framework

| Property | Value |
|----------|-------|
| Framework | Rust built-in harness (`cargo test`, libtest) + doctests; DB-тесты через `#[tokio::test]` |
| Config file | нет для Rust; `docker-compose.yml` (создаётся этой фазой) даёт PostgreSQL |
| Quick run command | `cargo test -p sqlx-admin-core` (без БД: unit-тесты) |
| Full suite command | `DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres cargo test --workspace --all-features` |

### Phase Requirements → Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| SCHEMA-01 | Таблицы/views только из allowed schemas, без внутренних таблиц и партиций-детей | integration (PG) | `cargo test -p sqlx-admin-core --test introspection discovers_only_browsable_relations` | ❌ Wave 0 |
| SCHEMA-02 | Колонки: тип, udt, nullable, default, PK-флаг, max length | integration (PG) | `cargo test -p sqlx-admin-core --test introspection column_metadata_is_complete` | ❌ Wave 0 |
| SCHEMA-03 | FK: child -> parent table/column, display column | integration (PG) | `cargo test -p sqlx-admin-core --test introspection foreign_keys_map_to_parents` | ❌ Wave 0 |
| SCHEMA-04 | Enum-варианты в порядке enumsortorder | integration (PG) | `cargo test -p sqlx-admin-core --test introspection enum_variants_are_ordered` | ❌ Wave 0 |
| SCHEMA-05 | Refresh видит новую таблицу; ошибка сохраняет старый граф | integration (PG) | `cargo test -p sqlx-admin-core --test introspection refresh_swaps_atomically` | ❌ Wave 0 |
| QUERY-01 | `per_page` cap 100, default 25 | unit | `cargo test -p sqlx-admin-core query::params::tests` | ❌ Wave 0 |
| QUERY-02 | Сортировка allowlist + enum направления | unit + integration | `cargo test -p sqlx-admin-core query::params::tests sort_` | ❌ Wave 0 |
| QUERY-03 | `q` биндится, wildcard-ы экранируются | unit (SQL text) + integration | `cargo test -p sqlx-admin-core query::builder::tests search_` | ❌ Wave 0 |
| QUERY-04 | Операторы фильтров, allowlist колонки | unit + integration | `cargo test -p sqlx-admin-core query::params::tests filter_` | ❌ Wave 0 |
| QUERY-05 | Detail по простому и составному PK | integration (PG) | `cargo test -p sqlx-admin-core --test query detail_by_composite_key` | ❌ Wave 0 |
| QUERY-06 | Approx count при оценке > 100k; keyset для глубоких страниц | integration (PG) | `cargo test -p sqlx-admin-core --test query deep_page_uses_keyset` | ❌ Wave 0 |
| QUERY-07 | Hostile-идентификаторы не попадают в SQL; все значения биндятся | unit + integration | `cargo test -p sqlx-admin-core --test query hostile_identifiers_never_reach_sql` | ❌ Wave 0 |
| UI-01 | Askama layout/list/detail рендерятся сервером | unit (render) | `cargo test -p sqlx-admin-core ui::templates::tests` | ❌ Wave 0 |
| UI-02 | Ассеты отдаются с MIME из бинарника | unit | `cargo test -p sqlx-admin-core ui::assets::tests` | ❌ Wave 0 |
| UI-03 | `dataTable()` синхронизирует URL state | manual + smoke | Ручной чек-лист (нет JS-раннера в Rust-тестах); eslint покрывает синтаксис | ❌ Wave 0 |
| UI-04 | Responsive 375/768/1024/1440, dark/light, focus, контраст | manual | Чек-лист ui-ux-pro-max + ручная проверка в браузере | ❌ Wave 0 |
| UI-05 | Дизайн прошёл через ui-ux-pro-max, решения в `docs/frontend.md` | manual + docs | Проверка содержимого `docs/frontend.md` | ❌ Wave 0 (скилл не установлен) |

### Sampling Rate

- **Per task commit:** `cargo test -p sqlx-admin-core` + `cargo clippy --all-targets --all-features -- -D warnings`.
- **Per wave merge:** `cargo fmt --all --check && cargo test --workspace --all-features` (с `DATABASE_URL`).
- **Phase gate:** полный набор + `cargo deny check` + `cargo audit` + `npm run lint` + `sqlfluff lint` зелёные до `/gsd-verify-work`.

### Wave 0 Gaps

- [ ] `docker-compose.yml` - PostgreSQL 17 с healthcheck и дефолтным `DATABASE_URL`.
- [ ] `crates/sqlx-admin-core/tests/support/` - создание уникальной схемы на тест, фикстуры (таблицы, view, enum, FK, составной PK, hostile-имена), teardown.
- [ ] `crates/sqlx-admin-core/tests/fixtures.sql` (или модуль с SQL) - стиль под `.sqlfluff`.
- [ ] Async-миграция `handle` + обновление `tests/contract.rs` и e2e-крейта (`#[tokio::test]`).
- [ ] `crates/sqlx-admin-core/assets/` и `templates/` с начальными файлами, чтобы rust-embed/Askama компилировались.
- [ ] Расширение `scripts/lint.sh`/`package.json` для CSS/JS/HTML внутри крейта и ignore для вендоренного Alpine.
- [ ] `deny.toml`: skip для `windows-link` (и `getrandom` при TLS), allow для CDLA-Permissive-2.0 при TLS.

## Security Domain

`security_enforcement: true`, ASVS level 1 [VERIFIED: .planning/config.json:52-53].

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | Встраивающее приложение владеет аутентификацией; панель получает `AdminActor`. |
| V3 Session Management | no | Сессий нет. |
| V4 Access Control | partial | В Phase 3 граф - это allowlist доступа к таблицам; настраиваемые include/exclude - SEC-03 в Phase 5. |
| V5 Input Validation | yes | Типизированный парсер query-параметров, PK-codec, allowlist идентификаторов, typed 400, `::text` fallback. |
| V6 Cryptography | no | CSRF HMAC - Phase 4. |

### Known Threat Patterns for the Askama + SQLx + Alpine stack

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| SQL injection через имя таблицы/колонки/sort/filter | Tampering | `SchemaGraph` allowlist -> quoting с удвоением кавычек -> только канонические имена графа; hostile-fixture тесты. |
| SQL injection через значение | Tampering | `QueryBuilder::push_bind` для каждого значения; тест «значение не встречается в тексте SQL». |
| XSS через данные БД в шаблоне | Tampering / Info disclosure | Askama auto-escaping (`" & ' < >` -> числовые сущности), `|safe` только для доверенных фрагментов; тест на `<script>` в ячейке. |
| Path traversal в `/assets/{path}` | Tampering / Info disclosure | Route уже отвергает `.`/`..`/control/decoded separators; rust-embed - точная карта встроенных ключей, без файловой системы в release. |
| LIKE-wildcard abuse (`%`, `_`) в поиске | Tampering | Экранирование `%`/`_`/`\` и `ESCAPE '\'`; значение биндится. |
| DoS через `per_page`/`page` | Denial of service | Cap 100, checked-арифметика, keyset для глубоких страниц, отсутствие COUNT в глубоком режиме. |
| Утечка текста БД/ошибок | Information disclosure | `AdminError::public_message` отбрасывает payload `Database`/`Internal` (Phase 1), лог только через tracing. |
| CSP / `unsafe-eval` | Tampering | Alpine CSP build, никаких inline-скриптов; строгий CSP можно добавить заголовком в Phase 4+. |
| MIME sniffing ассетов | Spoofing | `X-Content-Type-Options: nosniff` + корректный Content-Type из mime_guess. |
| Open redirect через 301 `Location` | Spoofing | Уже закрыто в Phase 1-2 (канонический путь, HeaderValue). |

## Sources

### Primary (HIGH confidence)
- Репозиторий, прочитанный в этой сессии: `SPEC.md`, `AGENTS.md`, `Cargo.toml`, `.planning/config.json`, `03-CONTEXT.md`, `01-CONTEXT.md`, `01-RESEARCH.md`, `02-CONTEXT.md`, `02-VERIFICATION.md`, `REQUIREMENTS.md`, `ROADMAP.md`, `STATE.md`, `PROJECT.md`, `docs/{architecture,security,frontend,development}.md`, `deny.toml`, `.sqlfluff`, `eslint.config.mjs`, `stylelint.config.mjs`, `scripts/lint.sh`, `crates/sqlx-admin-core/src/{lib,panel,config,route,error,request,response}.rs`, `crates/sqlx-admin-core/tests/contract.rs`, `crates/sqlx-admin-{axum,actix}/src/lib.rs`, `crates/sqlx-admin-e2e/src/lib.rs`.
- Локальные исходники зависимостей из cargo-реестра: `sqlx-core-0.9.1`, `sqlx-postgres-0.9.1` (`src/value.rs`, `src/row.rs`, `src/type_info.rs`, `src/types/mod.rs`), `askama-0.16.1` (`src/lib.rs`, `src/error.rs`, `src/html.rs`, `src/filters/*`), `rust-embed-{8.14.0,impl-8.14.0,utils-8.14.0}`, `mime_guess-2.0.5`.
- Пробный крейт `/tmp/opencode/phase3-probe`: 5 тестов прошли (Askama render/escaping/inheritance/filters, rust-embed + MIME, SQLx dynamic decode, enum `::text`, flat query parsing); `cargo deny` прогон против копии `deny.toml`.
- Живая PostgreSQL 17 в Docker: каталоговые запросы, keyset с NULL, privilege-фильтр, партиции, массивы/домены/ranges, `quote_ident`.
- crates.io API и npm registry (`npm view`) для версий.
- `gsd-tools query package-legitimacy check` и `classify-confidence`.

### Secondary (MEDIUM confidence - official docs)
- docs.rs: `sqlx 0.9.1` (`sqlx::test`, `Row`, `QueryBuilder`), `askama 0.16.1`, `rust-embed 8.14.0`, `mime_guess 2.0.5`.
- <https://alpinejs.dev/advanced/csp> - CSP build, поддерживаемые и неподдерживаемые выражения.
- <https://www.postgresql.org/docs/17/catalogs.html> - система каталогов PostgreSQL 17.
- <https://docs.rs/sqlx/0.9.1/sqlx/attr.test.html> - требования `sqlx::test` (features `macros`/`migrate`, `DATABASE_URL`).

### Tertiary (LOW confidence - needs validation)
- Детали визуального дизайна (палитра, типографика) - определяются ui-ux-pro-max в ходе планирования/исполнения, не этим исследованием.
- Точная семантика keyset-режима D-11 (см. Open Questions).

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - версии сняты с crates.io/npm, легитимность проверена, крейты скомпилированы и протестированы в пробе.
- Architecture: MEDIUM-HIGH - структура модулей и поток данных подтверждены существующим кодом; решение об async `handle` и семантика keyset требуют подтверждения мейнтейнера.
- Pitfalls: HIGH - большинство ловушек воспроизведено (enum decode, экранирование, cargo deny дубли/лицензии, reltuples -1, NULL-keyset), остальные взяты из исходников и конфигов.

**Research date:** 2026-12-20
**Valid until:** 2027-01-19 (30 дней; askama 0.16.x, sqlx 0.9.x и alpine 3.x движутся, перед исполнением перепроверить версии)

