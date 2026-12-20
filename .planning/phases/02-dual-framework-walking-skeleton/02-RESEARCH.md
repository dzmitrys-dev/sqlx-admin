# Phase 2: Dual-Framework Walking Skeleton - Research

**Researched:** 2026-12-20
**Domain:** Rust HTTP-адаптеры Axum 0.8 / Actix-web 4 над framework-agnostic ядром + общий end-to-end HTTP-сьют
**Confidence:** HIGH для механики (все ключевые сценарии собраны и прогнаны в throwaway-пробе: 4 E2E-теста × 19 кейсов × 4 префикса; 18 кейсов проходят, кейс `/users/?page=2` падает идентично на обоих адаптерах и фиксирует дефект ядра - Pitfall 8; clippy clean под точной политикой линтов workspace); MEDIUM для выбора формы публичного API (это решения, которые нужно подтвердить).

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions
- **D-01:** Axum exposes `AdminPanelAxumExt::into_axum_router(self, base_path: &str) -> axum::Router` and Actix exposes `AdminPanelActixExt::into_actix_scope(self, base_path: &str) -> actix_web::Scope`, both consuming the panel. The returned value is already mounted at `base_path`. This deliberately deviates from `SPEC.md` §4.5's zero-arg Axum snippet so both adapters own stripping and base-path wiring identically (ADAPT-04); the deviation is noted for maintainer review. — **Reversibility:** costly — it is the public mount API both adapters and every downstream demo/template depend on.
- **D-02:** Adapter crates stay dependency-thin and logic-free: `sqlx-admin-axum` depends on `axum = "0.8"`, `tower = "0.5"` (tests) and `sqlx-admin-core = { path, version }`; `sqlx-admin-actix` depends on `actix-web = "4"` and `sqlx-admin-core = { path, version }`. No HTML, no routing policy, no SQL in either adapter.
- **D-03:** The `base_path` argument is the single source of truth: the adapter normalizes it through `AdminConfig`, writes it into the consumed panel's config, and mounts at exactly that prefix (`Router::nest` for Axum, `web::scope` for Actix). The stripped prefix and the rendered links can never drift. — **Reversibility:** costly — templates and demos in later phases build on this invariant.
- **D-04:** `AdminRequest.path` reaching core is always already relative to the mount. In this phase the observable proof of base-path rendering is the `301` redirect `Location` (canonical path prefixed with `base_path`) plus identical behavior under two different prefixes (`/admin`, `/internal/db`).
- **D-05:** A dedicated unpublished workspace member `crates/sqlx-admin-e2e` (`publish = false`) owns ONE request table and runs it unchanged against both frameworks' in-process test services: Axum via `tower::ServiceExt::oneshot`, Actix via `actix_web::test::{init_service, call_service, TestRequest}`. It depends on both adapters and the core.
- **D-06:** The suite asserts, for every request: status code, `Content-Type`, `Allow`/`Location` headers, and body bytes - equal between the two adapters AND equal to `AdminPanel::handle` called directly on the same `AdminRequest`. No network, no live server, no PostgreSQL.
- **D-07:** The request table covers all eight routes, a wrong method (405 + `Allow`), a non-canonical path (301), a malformed escape (400) and an unknown path (404), under at least two mount prefixes.
- **D-08:** Each adapter crate carries a test (or CI check) asserting its non-test source stays under 500 LOC (ADAPT-01/02).
- **D-09:** Shared translation lives in core as constructors/helpers on the DTOs (e.g. a request constructor taking method/path/query/headers/body/actor, and cookie-pair parsing); adapters only extract framework-specific pieces and convert types.
- **D-10:** Actix-web's `http` 0.2 types are converted at the adapter boundary into the core's `http` 1.x types (method via `as_str().parse()`, headers by iteration); no 0.2 type ever enters core. Axum already uses `http` 1.x and passes through directly.
- **D-11:** `AdminActor` is read from request extensions in both adapters (Axum `parts.extensions.get::<AdminActor>()`, Actix `req.extensions().get::<AdminActor>()`) and defaults to `None`.
- **D-12:** Response cookies are appended as separate `Set-Cookie` headers; `ResponseBody` maps to bytes without re-deriving `Content-Type` (core constructors already set it).

### the agent's Discretion
- Exact helper names/signatures on the DTOs, the size and shape of the shared request table, and how the LOC check is written.
- Whether the E2E crate's tests are one integration file or several modules.
- Feature naming inside the adapters (none are required by ADAPT-01/02).

### Deferred Ideas (OUT OF SCOPE)
None - discussion stayed within phase scope.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| ADAPT-01 | Axum 0.8 adapter mounts via an extension trait, only translates request/response types, and stays under 500 LOC | Проверенный `AdminPanelAxumExt::into_axum_router` на `nest_service` + `State` + `OriginalUri`; probe-адаптер 79 строк; LOC-guard через `include_str!`. |
| ADAPT-02 | Actix-web 4 adapter mounts via an extension trait with behavior identical to Axum, and stays under 500 LOC | Проверенный `AdminPanelActixExt::into_actix_scope` на `web::scope` + `web::Data` + `default_service`; конверсия http 0.2→1.x; probe-адаптер 114 строк. |
| ADAPT-03 | One shared end-to-end HTTP suite runs unchanged against both framework test servers | E2E-крейт с одной таблицей `cases()`, `tower::ServiceExt::oneshot` для Axum и `actix_web::test` для Actix; обе стороны сверяются с `AdminPanel::handle`. |
| ADAPT-04 | Both adapters strip an arbitrary mount base path identically, and the panel renders its base path into templates | Общий `AdminConfig::strip_mount`; E2E под `""`, `/admin`, `/internal/db`, `/admin/`; `301 Location` уже префиксуется базой в core (`/admin/users`). |
</phase_requirements>

## Summary

Phase 2 - это доказательство границы фреймворков. Ядро из Phase 1 уже отдаёт весь контракт (`AdminPanel::handle`, `AdminRequest`, `AdminResponse`, `ResponseBody`, `AdminError::into_response`), а оба adapter-крейта пустые. Чтобы не гадать о поведении Axum 0.8 и Actix-web 4, в `/tmp/opencode/adapter-probe` был собран probe-крейт с реальными зависимостями (`axum 0.8.9`, `actix-web 4.24.2`, `tower 0.5.3`, `tokio 1.54.2`) и полной копией `[workspace.lints]`. В нём реализованы оба адаптера и ОДИН общий request table, который прогоняется через оба in-process test service и сравнивается с прямым вызовом `AdminPanel::handle`. Итог: 18 из 19 кейсов проходят на обоих фреймворках под 4 префиксами (`""`, `/admin`, `/internal/db`, `/admin/`); единственный падающий кейс - query-редирект - падает идентично на обоих и фиксирует дефект ядра. `cargo clippy --all-targets -- -D warnings` чист, `cargo-deny`/`cargo-audit` настраиваются и проходят [VERIFIED: probe `/tmp/opencode/adapter-probe`, runs this session].

Три находки материально меняют план. Первая: `Router::nest("/admin", ...)` по документации Axum матчит `/admin`, но **не** `/admin/`, тогда как Actix `web::scope("/admin")` матчит оба - то есть при буквальном следовании D-03 адаптеры расходятся на самом частом URL (`/admin/` → 404 на Axum, 501/страница на Actix). Вторая: `Router::nest` паникует на пустом префиксе и на `/`, поэтому корневой mount требует отдельной ветки. Третья: `actix-web` с дефолтными фичами тянет `h2 0.3.27` и `cookie 0.16.2`, на которых `cargo-deny check advisories` падает (RUSTSEC-2026-0258, RUSTSEC-2026-0594); `actix-web = { version = "4", default-features = false }` убирает оба из графа и оставляет тесты рабочими [VERIFIED: cargo-deny 0.22.3 + cargo-audit 0.23.0 on probe].

Кроме этого, дубликаты крейтов вырастают: к существующему `hashbrown` в `deny.toml` нужно добавить `http` (1.6.0 у axum/tower против 0.2.12 внутри actix-http) и `syn` (proc-macro deps) [VERIFIED: cargo-deny bans in probe]. И найден реальный дефект контракта: редирект `301` теряет query string при проходе через адаптеры (`/users/?page=2` → `Location: /users` вместо `/users?page=2`), потому что `AdminPanel::handle` не переносит `AdminRequest.query_string` в `Location`; оба адаптера падают одинаково, значит чинить надо в ядре [VERIFIED: probe test failure].

**Primary recommendation:** монтировать Axum через `Router::nest_service` (отклонение от буквы D-03, требует подтверждения) с извлечением `OriginalUri`, Actix - через `web::scope`; относительный путь получать ОДНИМ хелпером в core (`AdminConfig::strip_mount`); всю общую трансляцию (cookie-пары, `ResponseBody` → bytes, конструктор `AdminRequest`) держать в core (D-09); `actix-web` подключать с `default-features = false`; в `deny.toml` добавить скипы `http` и `syn`; E2E-сьют оформить как unpublished workspace member `crates/sqlx-admin-e2e` (lib с таблицей запросов + по одному integration test на фреймворк).

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Mount/prefix (nest, scope, reachability) | Adapter | — | Только адаптер знает мехнику своего фреймворка; база - его единственная точка правды (D-03). |
| Base-path нормализация и strip | Core helper (`AdminConfig`) | Adapter (поставляет полный путь) | Один алгоритм на оба адаптера, чтобы префикс не мог разойтись (D-03/D-04). |
| Request translation (method, headers, cookies, body, actor) | Adapter | Core (конструкторы DTO, cookie-парсер) | Извлечение - framework-specific, разбор и форма DTO - общие (D-09/D-10/D-11). |
| Response translation (status, headers, cookies, body) | Adapter | Core (семантика заголовков и body) | Core уже решает, что писать; адаптер только конвертирует типы (D-12/D-14). |
| Routing, dispatch, error mapping, redirect | Core | — | `AdminPanel::handle` - единственная точка входа (CORE-01). |
| Parity proof (shared E2E table) | Test crate (`sqlx-admin-e2e`) | — | Одна таблица запросов, оба фреймворка, сравнение с core (D-05/D-06/D-07). |
| LOC-защита адаптеров | Adapter (test) | CI | ADAPT-01/02 требуют < 500 LOC без бизнес-логики. |

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `axum` | 0.8.9 (MSRV 1.80) | Axum-адаптер: `Router`, `Request`, `Body`, `State`, `OriginalUri` | Официальный фреймворк из ADAPT-01; версия из `[workspace.dependencies]`. [VERIFIED: Cargo.lock probe + crates.io registry cache] |
| `actix-web` | 4.24.2 (MSRV 1.89) | Actix-адаптер: `Scope`, `HttpRequest`, `HttpResponse`, `web::Bytes` | Официальный фреймворк из ADAPT-02. [VERIFIED: Cargo.lock probe] |
| `http` | 1.6.0 | Типы DTO ядра; цель конверсии в Actix-адаптере | Уже в `[workspace.dependencies]`; Actix-adapter'у нужен прямой dep, чтобы строить `AdminRequest`. [VERIFIED: workspace Cargo.toml + probe] |

### Supporting (dev/test only)

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| `tower` (feature `util`) | 0.5.3 | `ServiceExt::oneshot` для Axum in-process тестов | E2E-сьют и тесты Axum-адаптера. [VERIFIED: probe] |
| `tokio` (features `macros`, `rt`) | 1.54.2 | `#[tokio::test]` рантайм для обоих сьютов | Работает и для Actix test utilities - `#[actix_web::test]` не нужен. [VERIFIED: probe] |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| `Router::nest_service` (рекомендация) | `Router::nest` (буква D-03) | `nest` не матчит `/admin/` - расхождение с Actix; `nest_service` матчит `/admin`, `/admin/`, `/admin/{*tail}`. Требует подтверждения отклонения. |
| `#[tokio::test]` | `#[actix_web::test]` | Второе требует фичи `macros` у actix-web и тянет `actix-web-codegen`; первое проверено и работает без фич. |
| `http` 1.x напрямую в Actix-адаптере | Ре-экспорт `http` из core | Ре-экспорт расширяет публичный API ядра; прямой dep на 1 строку проще (D-02 перечисляет не все необходимые крейты). |
| `match_info().unprocessed()` в Actix | Общий `strip_mount(base, req.path())` | `unprocessed()` - нативный относительный путь (устойчив к внешним scope), но второй алгоритм; общий хелпер буквально реализует D-03. Оба проверены. |
| `web::Data<AdminPanel>` в Actix | Замыкание, захватившее `Arc<AdminPanel>` | `Data` идиоматичен и даёт экстрактор; замыкание хуже композируется. |
| `actix-web` с дефолтными фичами | `default-features = false` | Дефолты тянут `h2`/`cookie` с advisory; минимальные фичи не убирают ничего у embedding-приложения (фичи унифицируются вверх). |

**Installation (workspace dependencies):**

```toml
[workspace.dependencies]
axum = "0.8"
actix-web = { version = "4", default-features = false }
tower = { version = "0.5", features = ["util"] }
tokio = { version = "1", features = ["macros", "rt"] }
```

**Version verification performed this session** (cargo resolution в probe):

```text
axum 0.8.9 (rust-version 1.80) | actix-web 4.24.2 (1.89) | actix-http 3.23.3
tower 0.5.3 (1.64)            | tokio 1.54.2            | http 1.6.0 + http 0.2.12 (actix)
```

Все MSRV ниже workspace-ного 1.94, значит MSRV-job не может упасть из-за самих фреймворков [VERIFIED: rust-version в манифестах локального registry cache].

## Package Legitimacy Audit

Прогнано через `gsd-tools query package-legitimacy check --ecosystem crates axum actix-web tower tokio http`; все вердикты `OK` [VERIFIED: run this session].

| Package | Registry | Age | Downloads | Source Repo | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| `axum` | crates.io | с 2021-07 | 16.6M/wk | github.com/tokio-rs/axum | OK | Approved |
| `actix-web` | crates.io | с 2017-10 | 1.16M/wk | github.com/actix/actix-web | OK | Approved |
| `tower` | crates.io | с 2016-12 | 24.3M/wk | github.com/tower-rs/tower | OK | Approved |
| `tokio` | crates.io | с 2016-07 | 30.5M/wk | github.com/tokio-rs/tokio | OK | Approved |
| `http` | crates.io | с 2014 | 32.8M/wk | github.com/hyperium/http | OK | Approved |

**Packages removed due to `SLOP` verdict:** none
**Packages flagged as suspicious `SUS`:** none

## Architecture Patterns

### System Architecture Diagram

```text
HTTP request: GET /admin/users/?page=2
        │
        ├─ Axum: Router::nest_service("/admin", panel_router)
        │     └─ StripPrefix → uri.path() = "/users/", OriginalUri = "/admin/users/?page=2"
        │
        └─ Actix: web::scope("/admin")
              └─ req.path() = "/admin/users/", match_info().unprocessed() = "/users/"
        │
        ▼
adapter (sqlx-admin-axum | sqlx-admin-actix)
  - извлечь: method, full path, query, headers, cookies, body, actor (extension)
  - относительный путь: strip_mount(base_path, full_path) → "/users/"
  - построить AdminRequest (http 1.x types)
        │
        ▼
AdminPanel::handle
  Route::parse("/users/") → Redirect("/users")
  → base_path + "/users" → Location "/admin/users"
        │
        ▼
AdminResponse { status: 301, headers: {Location}, cookies: [], body: Empty }
        │
        ▼
adapter → native response (axum Response<Body> | actix HttpResponse)
```

### Recommended Project Structure

```text
crates/sqlx-admin-core/src/
├── config.rs        # + AdminConfig::strip_mount (single source of truth, D-03)
├── request.rs       # + AdminRequest::new + consuming setters, parse_cookie_pairs
├── response.rs      # + ResponseBody::into_bytes (hides #[non_exhaustive])
└── ...              # без изменений

crates/sqlx-admin-axum/
├── Cargo.toml       # axum.workspace, core path+version, tower/tokio (dev)
├── README.md
└── src/lib.rs       # AdminPanelAxumExt + mount + handler + конверсия (~100-150 LOC с доками)

crates/sqlx-admin-actix/
├── Cargo.toml       # actix-web.workspace, http.workspace, core path+version, tokio (dev)
├── README.md
└── src/lib.rs       # AdminPanelActixExt + scope + handler + 0.2→1.x конверсия (~150-200 LOC)

crates/sqlx-admin-e2e/               # publish = false (D-05)
├── Cargo.toml
├── src/lib.rs                      # Case, cases(), Observed, assert_matches_core, core_response
└── tests/
    ├── axum.rs                     # #[tokio::test] + tower::ServiceExt::oneshot
    └── actix.rs                    # #[tokio::test] + actix_web::test::{init_service, call_service}
```

### Pattern 1: Extension trait, монтирующий панель

**What:** trait в adapter-крейте реализуется для `AdminPanel` (локальный trait на чужом типе - orphan rule OK), потребляет панель и возвращает уже смонтированный framework-объект (D-01).
**When to use:** всегда; это единственная публичная точка входа адаптера.

```rust
// Source: probe src/axum_adapter.rs (compiled + E2E-tested this session)
pub trait AdminPanelAxumExt {
    /// Consumes the panel and returns a router already mounted at `base_path`.
    fn into_axum_router(self, base_path: &str) -> Router;
}

impl AdminPanelAxumExt for AdminPanel {
    fn into_axum_router(self, base_path: &str) -> Router {
        let base = AdminConfig::new().base_path(base_path);
        let panel = AdminPanel::new(self.config().clone().base_path(base.base_path_value()));
        let mounted = base.base_path_value().to_owned();
        let router = Router::new().fallback(handle).with_state(panel);
        if mounted.is_empty() {
            router                       // nest("") и nest("/") паникуют
        } else {
            Router::new().nest_service(&mounted, router)
        }
    }
}
```

### Pattern 2: Handler - тонкая конверсия вокруг `AdminPanel::handle`

**What:** извлечь framework-части, построить `AdminRequest`, вызвать `handle`, сконвертировать результат (Ok или `into_response`).
**When to use:** единственный handler каждого адаптера.

```rust
// Source: probe src/axum_adapter.rs
async fn handle(
    State(panel): State<AdminPanel>,
    OriginalUri(original_uri): OriginalUri,
    request: Request,
) -> Response {
    let (parts, body) = request.into_parts();
    let path = strip_mount(panel.config().base_path_value(), original_uri.path())
        .unwrap_or_else(|| original_uri.path())
        .to_owned();
    let body_bytes = to_bytes(body, MAX_BODY)
        .await
        .map(|bytes| bytes.to_vec())
        .unwrap_or_default();
    let admin_request = AdminRequest {
        method: parts.method,
        path,
        query_string: parts.uri.query().map(str::to_owned),
        headers: parts.headers.clone(),
        cookies: parse_cookie_pairs(&parts.headers),
        body_bytes,
        actor: parts.extensions.get::<AdminActor>().cloned(),
    };
    let response = match panel.handle(admin_request) {
        Ok(response) => response,
        Err(error) => error.into_response(),
    };
    into_axum_response(response)
}
```

### Pattern 3: Actix - scope + Data + ручной strip

**What:** `web::scope(base)` + `app_data(web::Data::new(panel))` + `default_service(web::to(handle))`; `HttpRequest::path()` возвращает полный путь, поэтому префикс срезается общим хелпером.
**When to use:** Actix-адаптер.

```rust
// Source: probe src/actix_adapter.rs
pub trait AdminPanelActixExt {
    /// Consumes the panel and returns a scope already mounted at `base_path`.
    fn into_actix_scope(self, base_path: &str) -> Scope;
}

impl AdminPanelActixExt for AdminPanel {
    fn into_actix_scope(self, base_path: &str) -> Scope {
        let base = AdminConfig::new().base_path(base_path);
        let panel = AdminPanel::new(self.config().clone().base_path(base.base_path_value()));
        web::scope(base.base_path_value())
            .app_data(web::Data::new(panel))
            .default_service(web::to(handle))
    }
}

async fn handle(req: HttpRequest, body: web::Bytes, panel: web::Data<AdminPanel>) -> HttpResponse {
    let relative = strip_mount(panel.config().base_path_value(), req.path()).unwrap_or(req.path());
    let Ok(method) = req.method().as_str().parse::<http::Method>() else {
        return into_actix_response(AdminError::BadRequest {
            message: "invalid HTTP method".to_owned(),
        }.into_response());
    };
    // query_string: "" -> None; headers: 0.2 -> 1.0; cookies: из сконвертированных заголовков
    // actor: req.extensions().get::<AdminActor>()  (нужен use actix_web::HttpMessage)
    // ...
}
```

### Pattern 4: Общая таблица запросов в E2E-крейте

**What:** один `Vec<Case>`; ожидаемое значение вычисляется прямым вызовом `AdminPanel::handle`, наблюдаемое - нормализуется из ответа каждого фреймворка; сравнение `assert_eq!` по (status, Content-Type, Allow, Location, body).
**When to use:** ADAPT-03; таблица не меняется между фреймворками.

```rust
// Source: probe src/shared.rs
pub struct Case { pub method: Method, pub path: &'static str, pub body: &'static [u8] }

pub fn cases() -> Vec<Case> {
    // 8 маршрутов + POST "/" (405 + Allow) + POST /schema/refresh (501)
    // + "/users/" и "//users" (301) + "/users/?page=2" (301 + query)
    // + "/users/%ZZ" (400) + "/nope/x/y/z" (404) + "/users/a%2Fb"
    // + HEAD /users + OPTIONS "/" + "/users?page=2"
}

impl Observed {
    pub fn assert_matches_core(&self, base: &str, case: &Case) {
        assert_eq!(self, &core_response(base, case), "adapter diverged from core for {} {}{}", case.method, base, case.path);
    }
}
```

### Anti-Patterns to Avoid

- **Матчить `AdminError` в адаптере:** дублирует статусы/заголовки и позволяет фреймворкам разойтись (D-14).
- **Прокидывать `actix_web::http`-типы в core:** CORE-03 запрещает Actix как зависимость; конверсия - только на границе (D-10).
- **Строить `Location` заново в адаптере:** core уже сформировал все заголовки; адаптер лишь переносит их.
- **Использовать `uri.path()` без `OriginalUri` в Axum:** `StripPrefix` съедает один лишний `/` на границе mount (`/admin//users` → `/users`), и поведение расходится с Actix.
- **`Router::nest("/admin", inner)` и надеяться на `/admin/`:** документировано обратное.
- **`actix-web` с дефолтными фичами:** тянет advisory-крейты.
- **Класть общие E2E-хелперы в `tests/common/mod.rs`:** `unreachable_pub`/`dead_code` под `-D warnings`; место хелперов - lib крейта.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Mount-механика Axum | Свою маршрутизацию/матчинг | `Router::nest_service` | Фреймворк уже решает префиксы, trailing slash и wildcard; ручное дублирование - это routing policy в адаптере. |
| Mount-механика Actix | Свой префиксный матчер | `web::scope` | Сегментно-безопасный prefix-match уже реализован в actix-router. |
| Конверсия http 0.2 ↔ 1.x | Собственные HTTP-типы | `as_str().parse()`, `from_bytes`, `from_u16` | Проверенные конструкторы валидируют токены/заголовки/статусы. |
| Парсинг cookie | Свой полноценный парсер | `split(';')` + `split_once('=')` в core | Формат пара name=value; `cookie`-крейт даёт дубликат версии (Phase 1 research). |
| Тело ответа → bytes | Матч `ResponseBody` в каждом адаптере | `ResponseBody::into_bytes` в core | `#[non_exhaustive]` требует wildcard; одно место - одно поведение (D-12). |
| In-process HTTP-клиент | Живой сервер + TCP | `tower::ServiceExt::oneshot` / `actix_web::test` | Быстро, без сети и портов (D-06). |
| Test-рантайм | Ручной `System::new`/`block_on` | `#[tokio::test]` | Работает для обоих наборов утилит. |
| Email/сессии/аутентификация | — | Вне scope | `AdminActor` приходит из расширений embedding-приложения. |

**Key insight:** адаптер должен содержать только извлечение framework-специфичных частей и конверсию типов; всё, что имеет политику (какой путь, какой статус, какие заголовки, какой body), уже решено в core.

## Common Pitfalls

### Pitfall 1: `Router::nest("/admin", ...)` не матчит `/admin/`
**What goes wrong:** `GET /admin/` на Axum уходит в 404 (outer fallback), на Actix - в панель (501/страница). Это самый частый URL панели.
**Why it happens:** документированное поведение Axum: «a nested router at `/foo` will match the path `/foo` (but not `/foo/`)» [CITED: axum-0.8.9/src/docs/routing/nest.md].
**How to avoid:** `nest_service`, который регистрирует и `{prefix}`, и `{prefix}/`, и `{prefix}/{*tail}` [VERIFIED: axum-0.8.9/src/routing/path_router.rs:246-283]. Требует подтверждения отклонения от D-03.
**Warning signs:** в E2E под `/admin` кейс `GET /admin/` возвращает 404 вместо ответа ядра.

### Pitfall 2: `Router::nest`/`nest_service` паникует на корневом mount
**What goes wrong:** `base_path = ""` → `nest("")` или `nest("/")` паникует.
**Why it happens:** `Router::nest` проверяет `path.is_empty() || path == "/"` и паникует с сообщением `"Nesting at the root is no longer supported. Use merge instead."`, а `validate_nest_path` содержит `assert!(path.starts_with('/')); assert!(path.len() > 1);` [VERIFIED: axum-0.8.9/src/routing/mod.rs:209-212, path_router.rs:518-520].
**How to avoid:** при пустом нормализованном base_path возвращать внутренний `Router` напрямую (проверено в probe).
**Warning signs:** паника при `into_axum_router("")` в тесте.

### Pitfall 3: `StripPrefix` схлопывает `//` на границе mount
**What goes wrong:** `/admin//users` доходит до handler как `/users` (Axum), а Actix видит `//users` и отвечает 301 на канонический путь; адаптеры расходятся.
**Why it happens:** `strip_prefix` в axum учитывает разделитель: `split_at` съедает один лишний `/` [VERIFIED: axum-0.8.9/src/routing/strip_prefix.rs:65-118 + probe debug].
**How to avoid:** брать путь из `OriginalUri` и срезать базу общим `strip_mount`, с fallback на уже срезанный `uri.path()`; либо исключить `//` на границе из таблицы и задокументировать.
**Warning signs:** кейс `//users` под префиксом: 501 на Axum, 301 на Actix.

### Pitfall 4: `HttpRequest::path()` в Actix - полный путь, не относительный
**What goes wrong:** внутри `web::scope("/admin")` `req.path()` возвращает `/admin/users`; без среза ядро увидит таблицу `admin`.
**Why it happens:** scope не переписывает URI [VERIFIED: actix-web-4.24.2/src/request.rs:163-165].
**How to avoid:** `strip_mount(base, req.path())`; альтернатива - `req.match_info().unprocessed()` (нативный относительный путь; проверено: `/admin` → `""`, `/admin/` → `/`, `/admin//users` → `//users`).
**Warning signs:** под `/admin` маршрут `/users` парсится как `/{table}` с table = "admin".

### Pitfall 5: Дубликат `http` 0.2 vs 1.x и другие дубликаты
**What goes wrong:** `cargo deny check` краснеет на `http` (1.6.0 у axum/tower, 0.2.12 внутри actix-http/actix-router/h2) и `syn` (2.x у derive_more-impl, 3.x у proc-macro deps).
**Why it happens:** Actix-web не мигрировал на http 1.x; дубликаты внутри чужих графов.
**How to avoid:** документированные скипы в `deny.toml` (проверено `cargo-deny` 0.22.3: без них - `error[duplicate]`, с ними bans проходит):
```toml
skip = [
    # sqlx 0.9.1 uses hashbrown 0.16 (hashlink) and 0.17 (indexmap) internally.
    { crate = "hashbrown" },
    # axum/tower use http 1.x; actix-web/actix-http/actix-router still use http 0.2.
    { crate = "http" },
    # Proc-macro host deps: derive_more-impl on syn 2, actix codegen deps on syn 3.
    { crate = "syn" },
]
```
**Warning signs:** `error[duplicate]: found 2 duplicate entries for crate 'http'`.

### Pitfall 6: `actix-web` с дефолтными фичами даёт advisory-ошибки
**What goes wrong:** `cargo deny check advisories` падает на `h2 0.3.27` (RUSTSEC-2026-0258, low) и `cookie 0.16.2` (RUSTSEC-2026-0594); `cargo-audit` тоже видит их.
**Why it happens:** дефолтные фичи `http2` и `cookies` тянут эти крейты через actix-http.
**How to avoid:** `actix-web = { version = "4", default-features = false }`. Проверено: `cargo tree` больше не содержит `h2`/`cookie`, `cargo-deny check` - advisories ok, `cargo-audit` - exit 0, все тесты проходят. Фичи аддитивны, поэтому приложение пользователя ничего не теряет.
**Warning signs:** `error[vulnerability]: h2 unbounded empty DATA frames` в policy job.

### Pitfall 7: `clippy::multiple_crate_versions` в новых крейтах
**What goes wrong:** `cargo clippy -D warnings` падает в adapter/e2e крейтах на дубликатах (`http`, `syn`, `hashbrown`; `base64` добавляется, если включены дефолтные фичи actix-web).
**Why it happens:** workspace-политика включает clippy `cargo` линты, а граф теперь содержит дубликаты [VERIFIED: probe errors; `cargo tree -d` → hashbrown, http, syn].
**How to avoid:** crate-local `#![allow(clippy::multiple_crate_versions)]` с комментарием-обоснованием в каждом затронутом крейте (прецедент: `sqlx-admin-core/src/lib.rs:13`). Не ослаблять `[workspace.lints]`.
**Warning signs:** `error: multiple versions for dependency 'http': 0.2.12, 1.6.0`.

### Pitfall 8: Query string теряется на 301 через адаптеры
**What goes wrong:** `/users/?page=2` через любой адаптер отвечает `Location: /users` вместо `/users?page=2`; прямой `parse_path("/users/?page=2")` сохраняет query.
**Why it happens:** `parse_path` сохраняет query, встроенный в path; адаптеры кладут query в `AdminRequest.query_string`, а `AdminPanel::handle` при редиректе его не переносит [VERIFIED: probe failure on both adapters; panel.rs:52-56].
**How to avoid:** в `AdminPanel::handle` при `ParsedPath::Redirect` добавлять `request.query_string` к `Location` (если не пуст и ещё не входит). Тогда поведение одинаково во всех трёх путях (core, Axum, Actix). Это закрывает WR-02 из `01-REVIEW`, а кейс с непустым base path закрывает IN-09.
**Warning signs:** E2E-кейс `GET {base}/users/?page=2` даёт `Location` без `?page=2` на обоих адаптерах.

### Pitfall 9: `#[non_exhaustive] ResponseBody` ломает исчерпывающий матч
**What goes wrong:** матч в адаптере не компилируется без wildcard-арм, а с одинаковым телом clippy ругается `match_same_arms`.
**Why it happens:** `ResponseBody` помечен `#[non_exhaustive]` [VERIFIED: response.rs:9-11].
**How to avoid:** единый `ResponseBody::into_bytes()` в core: известные варианты + одна wildcard-арм с комментарием «future variants render as empty».
**Warning signs:** `error[E0004]: non-exhaustive patterns`, затем `clippy::match_same_arms`.

### Pitfall 10: `HttpMessage` не в scope - `extensions()` не найден
**What goes wrong:** `req.extensions()` не компилируется.
**Why it happens:** метод приходит из трейта `actix_web::HttpMessage` (ре-экспорт actix-http) [VERIFIED: compile error in probe].
**How to avoid:** `use actix_web::HttpMessage;`.
**Warning signs:** `no method named 'extensions' found for struct 'HttpRequest'`.

### Pitfall 11: `web::Scope` не существует как тип
**What goes wrong:** `-> web::Scope` не компилируется («struct Scope is private»).
**Why it happens:** тип ре-экспортирован как `actix_web::Scope`; `web::scope()` - только функция [VERIFIED: actix-web-4.24.2/src/lib.rs:133-142].
**How to avoid:** возвращать `actix_web::Scope`.
**Warning signs:** `error[E0603]: struct Scope is private`.

### Pitfall 12: Тело запроса - разные лимиты и разные ответы на превышение
**What goes wrong:** Actix `web::Bytes` ограничен `PayloadConfig` (default 256 KiB); Axum `to_bytes(body, limit)` ограничен нашим числом; при превышении Actix отвечает своими 413, Axum - нашим 400/413.
**Why it happens:** разные экстракторы.
**How to avoid:** завести общий лимит в core (константа или поле `AdminConfig`), передать его в `to_bytes` и `web::PayloadConfig::new(limit)`; точную parity ответа на over-limit отложить до Phase 4 (тела реально используются там) и задокументировать.
**Warning signs:** POST > 256 KiB: один фреймворк принимает, другой режет.

### Pitfall 13: E2E-хелперы в `tests/common` не проходят strict lints
**What goes wrong:** `unreachable_pub` на `pub` items в test-бинарнике, `dead_code` на неиспользуемых в одном из двух test-файлов, `unwrap_used` в helper-функциях (allow-unwrap-in-tests не покрывает не-`#[test]` функции).
**Why it happens:** `[workspace.lints]` применяется и к тестам [VERIFIED: clippy errors in probe; clippy.toml:8-11].
**How to avoid:** общие хелперы - в `src/lib.rs` E2E-крейта (pub + доки), helper-функции возвращают `Result`, тесты - `Result<(), Box<dyn Error>>` и используют `?`.
**Warning signs:** `error: unreachable 'pub' item`, `used 'unwrap()' on a 'Result' value`.

### Pitfall 14: Base path со спецсимволами
**What goes wrong:** `base_path`, содержащий `{` или сегмент с ведущим `:`/`*`, может паниковать в matchit/Axum v7 checks.
**Why it happens:** нормализация `AdminConfig` только режет `/`, не валидируя символы.
**How to avoid:** developer input; задокументировать ограничение или добавить валидирующий хелпер позже. Не блокирует Phase 2.
**Warning signs:** паника при mount с экзотическим префиксом.

## Code Examples

Все примеры ниже - из probe, скомпилированного под точной копией `[workspace.lints]` и clippy clean [VERIFIED: `/tmp/opencode/adapter-probe`, this session].

### Общий strip-хелпер (в core)
```rust
// Source: probe src/shared.rs
/// Strips the mount prefix from a full request path.
///
/// Segment-boundary safe: the mount prefix only matches whole leading
/// segments. Returns the path relative to the mount, `/` for the mount root
/// itself, or `None` when the path is not under the mount.
pub fn strip_mount<'a>(base_path: &str, full_path: &'a str) -> Option<&'a str> {
    if base_path.is_empty() {
        return Some(full_path);
    }
    match full_path.strip_prefix(base_path) {
        Some("") => Some("/"),
        Some(rest) if rest.starts_with('/') => Some(rest),
        _ => None,
    }
}
```

### Actix: конверсия заголовков и ответа (http 0.2 ↔ 1.x)
```rust
// Source: probe src/actix_adapter.rs
fn convert_headers(headers: &ActixHeaderMap) -> http::HeaderMap {
    let mut converted = http::HeaderMap::new();
    for (name, value) in headers {
        let Ok(name) = http::HeaderName::from_bytes(name.as_str().as_bytes()) else { continue };
        let Ok(value) = http::HeaderValue::from_bytes(value.as_bytes()) else { continue };
        converted.append(name, value);
    }
    converted
}

fn into_actix_response(response: AdminResponse) -> HttpResponse {
    let AdminResponse { status, headers, cookies, body } = response;
    let status = ActixStatusCode::from_u16(status.as_u16())
        .unwrap_or(ActixStatusCode::INTERNAL_SERVER_ERROR);
    let mut builder = HttpResponse::build(status);
    for (name, value) in &headers {
        let (Ok(name), Ok(value)) = (
            ActixHeaderName::from_bytes(name.as_str().as_bytes()),
            ActixHeaderValue::from_bytes(value.as_bytes()),
        ) else { continue };
        builder.append_header((name, value));
    }
    for cookie in cookies {
        if let Ok(value) = ActixHeaderValue::from_str(&cookie) {
            builder.append_header((SET_COOKIE, value));
        }
    }
    builder.body(body_bytes(body))
}
```

### Axum: конверсия ответа
```rust
// Source: probe src/axum_adapter.rs
fn into_axum_response(response: AdminResponse) -> Response {
    let AdminResponse { status, headers, cookies, body } = response;
    let mut native = Response::new(Body::from(body_bytes(body)));
    *native.status_mut() = status;
    *native.headers_mut() = headers;              // axum и core оба на http 1.x
    for cookie in cookies {
        if let Ok(value) = HeaderValue::from_str(&cookie) {
            native.headers_mut().append(SET_COOKIE, value);
        }
    }
    native
}
```

### LOC-guard (ADAPT-01/02)
```rust
// Source: probe tests/loc_guard.rs (passes under -D warnings)
#[test]
fn axum_adapter_stays_under_500_loc() {
    let lines = include_str!("../src/lib.rs").lines().count();
    assert!(lines < 500, "axum adapter grew to {lines} lines");
}
```

### Проверенный request table (19 кейсов)
```text
GET /, /assets/css/app.css, /users, /users/new, /users/42,
    /api/fk-lookup/users, /audit-logs, /schema/refresh, /users/a%2Fb, /users?page=2
POST /  (405 + Allow: GET), POST /schema/refresh (501)
GET /users/ (301), //users (301), /users/?page=2 (301 + query*), /users/%ZZ (400),
    /nope/x/y/z (404)
HEAD /users (501), OPTIONS / (405 + Allow)
*query-кейс сейчас падает одинаково на обоих адаптерах - это дефект ядра (Pitfall 8)
```
Прогнано под префиксами `""`, `/admin`, `/internal/db`, `/admin/`; все кейсы, кроме query-редиректа, совпали с core на обоих фреймворках.

### Query-редирект: текущий (падающий) результат
```text
// Source: probe test output, identical on both adapters
assertion `left == right` failed: adapter diverged from core for GET /users/?page=2
  left:  Observed { status: 301, location: Some("/users"), body: [] }
  right: Observed { status: 301, location: Some("/users?page=2"), body: [] }
```
Это кейс-драйвер для фикса WR-02: после правки `AdminPanel::handle` таблица должна стать зелёной без изменений в адаптерах.

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| `Router::nest("/", ...)` | `merge` для корня; `nest` паникует на `/` | axum 0.8 | Корневой mount - отдельная ветка. |
| `/:param` синтаксис | `/{param}` + v7 checks | axum 0.8 | Базовый путь не должен содержать сегменты с ведущим `:`/`*`. |
| `http` 0.2 везде | `http` 1.x в axum/tower, 0.2 внутри actix | 2023-2024 | Конверсия на границе Actix (D-10), deny-skip. |
| actix-web с дефолтными фичами | Минимальные фичи в библиотечном крейте | всегда | Меньше графа, нет advisory `h2`/`cookie`. |
| `#[actix_web::test]` | `#[tokio::test]` для in-process тестов | actix-web 4 (actix-rt на tokio) | Не нужна фича `macros`. |
| `web::scope` + ручной префикс-матч | `match_info().unprocessed()` (альтернатива) | actix 4 | Нативный относительный путь без строковых операций. |

**Deprecated/outdated:**
- `cookie` 0.16 через actix-http (advisory) - не включать `cookies` feature.
- `Router::nest` для trailing-slash-корня - не работает по дизайну.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | `actix-web` можно подключать с `default-features = false` и это не ломает embedding-приложение | Standard Stack / Pitfall 6 | Фичи аддитивны: приложение с дефолтами всё получит; наш workspace остаётся лёгким. Низкий риск. |
| A2 | Отклонение от D-03 (`nest_service` вместо `nest`) приемлемо | Summary / Pitfall 1 | D-03 помечен «costly reversibility» - нужен явный approve мейнтейнера; иначе `/admin/` остаётся 404 на Axum. |
| A3 | Axum-путь берём из `OriginalUri` + `strip_mount`, fallback на `uri.path()` | Pitfall 3 / Pattern 2 | При вложенности глубже `base_path` fallback сохраняет корректность; при префиксном совпадении чужого пути возможен неверный strip - только при misuse контракта. |
| A4 | `#[tokio::test]` достаточно для Actix test utilities | Standard Stack | Проверено: `init_service`/`call_service`/`read_body` работают. |
| A5 | Разрешённый граф транзитивных зависимостей совместим с MSRV 1.94 | Environment Availability | Локально 1.98; проверка только в CI `msrv`. При провале - pin через `cargo update --precise`. |
| A6 | «admin HTML» из success criterion 1 = `AdminResponse` ядра (в Phase 2 ещё нет шаблонов) | Summary | Если планировщик поймёт буквально, придётся добавить HTML-заглушку - это противоречит границе фазы («no UI templates»). |
| A7 | Over-limit тело запроса может отличаться по ответу между фреймворками до Phase 4 | Pitfall 12 | Не влияет на ADAPT-01..04 в этой фазе. |

## Open Questions (RESOLVED)

All five questions are resolved (auto mode, decisions recorded inline):

| # | Resolution |
|---|------------|
| 1 | Use `Router::nest_service` + `OriginalUri` on Axum; the deviation from D-03's literal `Router::nest` is accepted because D-03's invariant (single source for stripped prefix and rendered links) is preserved. Note it in the PR. |
| 2 | `AdminConfig::strip_mount(&self, path)` as a method, with unit tests for root/exact/trailing/double-slash/non-match. |
| 3 | Body limit is one constant in core + `PayloadConfig` in Actix; response parity for over-limit bodies is deferred to Phase 4. |
| 4 | The Actix adapter takes `http.workspace = true` directly (no core re-export). |
| 5 | Fix the query-loss redirect bug in `AdminPanel::handle` (shared defect, WR-02 from `01-REVIEW.md`). |


1. **`Router::nest` vs `nest_service` (D-03).**
   - What we know: `nest` документированно не матчит `/admin/`; `nest_service` матчит и ведёт себя идентично Actix-scope.
   - What's unclear: готов ли мейнтейнер принять отклонение от буквы D-03.
   - Recommendation: `nest_service` + пометка отклонения в PR (как сделано с D-01/SPEC §4.5).

2. **Где именно живёт strip-хелпер?**
   - What we know: база - в `AdminConfig`, логика - чистая функция.
   - What's unclear: метод `AdminConfig::strip_mount(&self, path)` или свободная `config::strip_mount(base, path)`.
   - Recommendation: метод на `AdminConfig` (база и её интерпретация в одном типе), с unit-тестами на root/exact/trailing/double-slash/non-match.

3. **Лимит тела запроса.**
   - What we know: Actix default 256 KiB, Axum - наш аргумент.
   - What's unclear: значение (256 KiB? 2 MiB?) и как отвечать на превышение.
   - Recommendation: константа в core + `PayloadConfig` в Actix; parity ответа отложить до Phase 4.

4. **`http` как прямой dep Actix-адаптера против ре-экспорта из core.**
   - Recommendation: прямой `http.workspace = true` (минимально, без расширения API ядра).

5. **Фикс query-редиректа в ядре.**
   - Recommendation: чинить в `AdminPanel::handle` (Pitfall 8), это общий дефект, а не адаптерный.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust stable | build/test/clippy | ✓ | 1.98.0 | — |
| Rust 1.94.0 | MSRV check | ✗ | — | CI `msrv` job |
| Network (crates.io/static.crates.io) | добавление axum/actix в workspace | ✓ | — | локальный registry cache уже содержит axum 0.8.9/tower 0.5.3; actix-web скачан в probe |
| `cargo-deny` | policy gate | ✓ | 0.22.3 (`/tmp/opencode/bin`) | CI `taiki-e/install-action` |
| `cargo-audit` | advisory gate | ✓ | 0.23.0 (`/tmp/opencode/bin`) | CI |
| PostgreSQL | — | не нужен | — | Phase 2 не трогает БД |
| `actix-web`/`axum` в workspace | реализация | ✗ | — | добавить в `[workspace.dependencies]` (Network ✓) |

**Missing dependencies with no fallback:** none that block execution.
**Missing dependencies with fallback:** MSRV-тулчейн (проверяется в CI), фреймворки (добавляются в плане).

## Validation Architecture

`workflow.nyquist_validation` = `true` в `.planning/config.json:27` [VERIFIED: config].

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust built-in test harness (libtest) + `#[tokio::test]` |
| Config file | none - inline unit-модули и integration `tests/` |
| Quick run command | `cargo test -p sqlx-admin-e2e` |
| Full suite command | `cargo test --workspace --all-features` |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| ADAPT-01 | Axum mount через extension trait, только конверсия, < 500 LOC | integration | `cargo test -p sqlx-admin-e2e --test axum` + `cargo test -p sqlx-admin-axum --test loc` | ❌ Wave 0 |
| ADAPT-02 | Actix mount, поведение идентично Axum, < 500 LOC | integration | `cargo test -p sqlx-admin-e2e --test actix` + `cargo test -p sqlx-admin-actix --test loc` | ❌ Wave 0 |
| ADAPT-03 | Один сьют без изменений на обоих серверах | integration | `cargo test -p sqlx-admin-e2e` | ❌ Wave 0 |
| ADAPT-04 | Strip произвольного base path идентично; Location содержит base | integration | кейсы с префиксами `/admin`, `/internal/db`, `/admin/` в сьюте | ❌ Wave 0 |
| (регрессия core) | Query сохраняется на 301 | unit | `cargo test -p sqlx-admin-core panel::tests` | ❌ Wave 0 (тест отсутствует) |
| (helper-контракты) | strip_mount, cookie pairs, body bytes | unit | `cargo test -p sqlx-admin-core` | ❌ Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test -p sqlx-admin-e2e`
- **Per wave merge:** `cargo fmt --all --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test --workspace --all-features`
- **Phase gate:** full suite + `cargo deny check` + `cargo audit` + docs/config linters before `/gsd-verify-work`

### Wave 0 Gaps
- [ ] `crates/sqlx-admin-e2e/` - новый крейт (таблица запросов, два integration-теста)
- [ ] `crates/sqlx-admin-axum/tests/loc.rs` и `crates/sqlx-admin-actix/tests/loc.rs` - LOC-guard
- [ ] `crates/sqlx-admin-core/src/{config,request,response}.rs` - тесты новых хелперов
- [ ] `crates/sqlx-admin-core/src/panel.rs` - регрессионный тест на query-редирект
- [ ] `deny.toml` - скипы `http` и `syn`
- [ ] документация: `docs/architecture.md`, `docs/development.md`, README/llms.txt (контракт AGENTS.md)

## Security Domain

`security_enforcement: true`, ASVS level 1 [VERIFIED: .planning/config.json:52-54].

### Applicable ASVS Categories
| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | Auth владеет embedding-приложение; `AdminActor` приходит из extensions. |
| V3 Session Management | no | Сессий нет; cookies только прокидываются. |
| V4 Access Control | no | Политики таблиц - Phase 5. |
| V5 Input Validation | yes | Ядро валидирует путь/сегменты; адаптер обязан не доверять framework-данным и не терять их: header/method/status конверсия только через валидирующие конструкторы (`from_bytes`, `from_str`, `parse`, `from_u16`). |
| V6 Cryptography | no | CSRF HMAC - Phase 4. |

### Known Threat Patterns for the adapter boundary
| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Header injection через конверсию ответа | Tampering | `HeaderName::from_bytes`/`HeaderValue::from_bytes`; невалидные пропускаются; core уже строит `Location` через `HeaderValue`. |
| Path traversal через mount-префикс | Tampering / Information disclosure | `strip_mount` сегментно-безопасен; ядро отклоняет `.`/`..`/control-сегменты. |
| DoS гигантским телом | Denial of service | Общий лимит + `PayloadConfig`; `to_bytes` с лимитом. |
| Panic-DoS на хосте/заголовках | Denial of service | Нет `unwrap`/`expect`/индексации в adapter-коде; все конверсии fallible с явной обработкой. |
| Response splitting через `Set-Cookie` | Tampering | `HeaderValue::from_str` на каждой cookie-строке. |
| Потеря query/искажение пути (логическая ошибка) | Tampering | Общий strip-хелпер + E2E-кейсы с query, double slash, encoded slash. |
| Доверие к «уже проверенному» пути фреймворка | Elevation of privilege | Граница: всё из framework - untrusted; policy только в core. |

## Sources

### Primary (HIGH confidence - verified this session)
- Probe `/tmp/opencode/adapter-probe`: реальные `axum 0.8.9`, `actix-web 4.24.2`, `tower 0.5.3`, `tokio 1.54.2`, копия `[workspace.lints]` и `clippy.toml`; оба адаптера + 19-кейсовый общий сьют под 4 префиксами; `cargo test`, `cargo clippy --all-targets -- -D warnings` (clean), `cargo-deny 0.22.3`, `cargo-audit 0.23.0`.
- Локальный registry source: `axum-0.8.9` (`routing/mod.rs`, `routing/path_router.rs`, `routing/strip_prefix.rs`, `extract/original_uri.rs`, `docs/routing/nest.md`), `actix-web-4.24.2` (`scope.rs`, `request.rs`, `test/`, `types/payload.rs`), `actix-router-0.5.9` (`resource.rs`, `path.rs`), `http-1.6.0`, `tower-0.5.3`.
- `gsd-tools query package-legitimacy check --ecosystem crates axum actix-web tower tokio http` - все `OK`.
- Репозиторные файлы: `02-CONTEXT.md`, `01-CONTEXT.md`, `01-RESEARCH.md`, `01-VERIFICATION.md`, `REQUIREMENTS.md`, `ROADMAP.md`, `STATE.md`, `SPEC.md` (§3, §4.1, §4.5), `AGENTS.md`, `Cargo.toml`, `deny.toml`, `clippy.toml`, `docs/architecture.md`, `docs/development.md`, `crates/sqlx-admin-core/src/*.rs`.

### Secondary (MEDIUM confidence - official docs/metadata)
- crates.io/static registry metadata: версии и `rust-version` для `axum 0.8.9`, `actix-web 4.24.2`, `tower 0.5.3`, `tokio 1.54.2`.
- RustSec advisories RUSTSEC-2026-0258 (`h2`) и RUSTSEC-2026-0594 (`cookie 0.16`).

### Tertiary (LOW confidence - training knowledge, needs validation)
- Точная формулировка рекомендации по лимиту тела и parity ответа на over-limit (решение отложено до Phase 4).
- Ожидание, что MSRV-aware resolver edition 2024 сам выберет совместимые с 1.94 транзитивные версии.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - версии разрешены cargo, MSRV проверены, legitimacy OK.
- Architecture: HIGH - оба адаптера и общий сьют собраны и прогнаны; конверсии проверены компилятором и тестами.
- Pitfalls: HIGH - каждая крупная находка воспроизведена (nest vs nest_service, `//`-схлопывание, дубликаты, advisory, query-loss, lint-отказы).

**Research date:** 2026-12-20
**Valid until:** 2027-01-19 (30 дней; axum 0.8.x и actix-web 4.x движутся быстро - перепроверить версии при старте Phase 3).
