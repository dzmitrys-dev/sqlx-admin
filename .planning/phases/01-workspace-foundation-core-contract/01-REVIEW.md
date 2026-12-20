---
phase: 01-workspace-foundation-core-contract
reviewed: 2026-12-20T09:53:03Z
depth: deep
files_reviewed: 18
files_reviewed_list:
  - .github/workflows/quality.yml
  - Cargo.toml
  - crates/sqlx-admin-actix/Cargo.toml
  - crates/sqlx-admin-axum/Cargo.toml
  - crates/sqlx-admin-core/Cargo.toml
  - crates/sqlx-admin-core/src/config.rs
  - crates/sqlx-admin-core/src/error.rs
  - crates/sqlx-admin-core/src/lib.rs
  - crates/sqlx-admin-core/src/panel.rs
  - crates/sqlx-admin-core/src/request.rs
  - crates/sqlx-admin-core/src/response.rs
  - crates/sqlx-admin-core/src/route.rs
  - crates/sqlx-admin-core/tests/contract.rs
  - crates/sqlx-admin-macros/Cargo.toml
  - crates/sqlx-admin/Cargo.toml
  - deny.toml
  - docs/architecture.md
  - docs/development.md
findings:
  critical: 0
  warning: 5
  info: 9
  total: 14
  necessity: 0
status: issues_found
---

# Phase 1: Code Review Report

**Reviewed:** 2026-12-20T09:53:03Z
**Depth:** deep
**Files Reviewed:** 18
**Status:** issues_found

## Summary

Проверены все 18 файлов фазы: контракт `sqlx-admin-core` (DTO, route parser, `AdminError`, dispatcher), манифесты пяти крейтов, `quality.yml`, `deny.toml` и синхронизированные docs. Контрактные решения D-01..D-15 в целом соблюдены: core не зависит от `axum`/`actix-web` (проверено `cargo tree -p sqlx-admin-core -e normal,dev`), `AdminError::into_response` живёт в core и не выпускает наружу текст `sqlx::Error` (sentinel-тесты), `parse_path` не паникует на враждебном вводе, все публичные элементы задокументированы.

Verification, выполненная локально: `cargo test --workspace --all-features` (55 unit + 6 contract тестов, green), `cargo clippy --all-targets --all-features -- -D warnings`, `cargo fmt --all --check`, `cargo doc --no-deps` (без warning'ов), `taplo lint`, `markdownlint-cli2`, `typos`. `cargo-deny`, `cargo-audit` и `yamllint` локально не установлены - эти проверки остаются за CI.

Critical-находок нет. Основные проблемы: канонический 301 выдаётся до валидации сегментов (Location может уйти за пределы mount), query string теряется при redirect в реальном adapter-потоке, guard CORE-03 в CI не видит feature-gated/build-зависимости, у jobs нет `timeout-minutes`, а поле `cookies` в публичном контракте не валидируется.

## Warnings

### WR-01: Канонический redirect выдаётся до валидации сегментов - Location уходит за пределы mount

**File:** `crates/sqlx-admin-core/src/route.rs:126-132`
**Issue:** `parse_path` сравнивает `canonical != path` и возвращает `ParsedPath::Redirect` **до** percent-decoding и проверки `is_forbidden`. Поэтому путь с пустыми и dot-сегментами проходит: `//../users` даёт `Redirect("/../users")`, а при `base_path("/admin")` dispatcher строит Location `/admin/../users` (`panel.rs:53-56`), который браузер нормализует в `/users` - same-origin open redirect за пределы admin-mount. Дополнительно: `/users/\u{1}/` даёт `Redirect` с control-символом, `AdminResponse::redirect` молча отбрасывает такой Location (`response.rs:93-99`), и клиент получает 301 без Location. Инвариант из теста `redirect_targets_reparse_to_routes` (`route.rs:329-345`) в общем случае не выполняется: `//users/%ZZ` редиректит на `/users/%ZZ`, который затем отвечает 400. Cross-origin redirect невозможен (canonical всегда начинается с одного `/`), поэтому это не Critical.
**Fix:** Валидировать до редиректа - декодировать сегменты и прогнать `is_forbidden` (плюс проверку `%`-escape) до сравнения с canonical, либо отклонять raw-сегменты `.`/`..` и control-символы при построении redirect target:
```rust
let decoded = raw_segments.iter().map(|raw| decode_segment(raw)).collect::<Result<Vec<_>, _>>()?;
if decoded.iter().any(|segment| is_forbidden(segment)) {
    return Err(ParseError::BadSegment);
}
if canonical != path {
    return Ok(ParsedPath::Redirect(/* ... */));
}
```
И добавить кейсы `//users/%ZZ`, `//../users`, `/users//%2e%2e` в matrix.

### WR-02: Query string теряется при redirect в реальном adapter-потоке

**File:** `crates/sqlx-admin-core/src/panel.rs:44-56`
**Issue:** `AdminPanel::handle` деструктурирует `AdminRequest { method, path, .. }` и никогда не читает `query_string`; `parse_path` сохраняет query только если он встроен в `path` (`route.rs:116-131`). По контракту `AdminRequest.path` - это только путь, а query живёт в `query_string` (`request.rs:36-39`), поэтому adapter-форма `GET /users/?page=2` превращается в 301 на `/admin/users` без `page=2` - проверено запуском. Тест `redirects_preserve_the_query_string` (`route.rs:323-326`) проверяет форму, которая через adapter недостижима.
**Fix:** В `handle` при построении Location добавлять `request.query_string`, если он не пуст:
```rust
let target = match query {
    Some(query) if !query.is_empty() => format!("{base}{to}?{query}"),
    _ => format!("{base}{to}"),
};
```
Либо документировать, что adapter обязан передавать path_and_query в `path`, и убрать отдельное поле.

### WR-03: CI-guard CORE-03 не видит feature-gated и build-зависимости

**File:** `.github/workflows/quality.yml:62-66`
**Issue:** `cargo tree -p sqlx-admin-core -e normal,dev` запускается без `--all-features`: optional-зависимости, не входящие в default features, в граф не попадут (проверено на пробном крейте - `cargo tree` без `--all-features` скрывает optional dep). `-e normal,dev` также не включает build edges. Значит опциональная `axum` за feature или build-dependency прошли бы guard, хотя CORE-03 запрещает любую зависимость. Та же команда продублирована в `docs/development.md:72`.
**Fix:**
```shell
out=$(cargo tree -p sqlx-admin-core --all-features -e normal,build,dev)
! grep -Eq ' (axum|actix-web) v[0-9]' <<<"$out"
```
Обновить и docs-страницу.

### WR-04: У jobs workflow нет timeout-minutes

**File:** `.github/workflows/quality.yml:22-24` (касается всех jobs: `rust`, `msrv`, `rust-policy`, `docs-config`, `links`, `shell-sql`, `secrets`, `commits`)
**Issue:** Ни один job с `runs-on:` не задаёт `timeout-minutes` - зависший job держит runner до 6-часового дефолта. Пункт rubric CI/CD-ревью; проблема существовала до фазы, но файл входит в scope.
**Fix:** Добавить в каждый job, например `timeout-minutes: 30` (для `rust`/`msrv` можно 45).

### WR-05: `AdminResponse.cookies` - невалидированные строки для verbatim append

**File:** `crates/sqlx-admin-core/src/response.rs:29-30`
**Issue:** `cookies: Vec<String>` документирован как "ready to append verbatim": adapter добавит значения в `Set-Cookie` без проверки. Все остальные динамические заголовки уже проходят через `HeaderValue` (`redirect`, `bytes`, `Allow`), а это поле - единственная дыра в контракте. Когда Phase 3 начнёт ставить CSRF-cookie, значение, собранное из данных с CR/LF, станет header injection. Сейчас сеттера нет, поэтому это латентный риск, а не эксплуатируемая уязвимость.
**Fix:** Либо сделать поле `Vec<HeaderValue>`, либо дать валидирующий setter (`fn cookie(mut self, value: &str)` через `HeaderValue::from_str` с отбрасыванием невалидного), либо как минимум документировать в поле обязательную валидацию на стороне adapter'а.

## Info

### IN-01: `AdminResponse::text` кладёт plain text в `ResponseBody::Html`

**File:** `crates/sqlx-admin-core/src/response.rs:53-61`
**Issue:** Семантическое несовпадение варианта и содержимого (`ResponseBody::Html` документирован как "Rendered HTML markup"). Тело 404 содержит отражённый путь из запроса (`error.rs:110`), так что adapter, который решит рендерить `Html`-вариант как markup, а не по `Content-Type`, получит XSS. Сейчас защищает корректный `text/plain; charset=utf-8`.
**Fix:** Добавить `ResponseBody::Text(String)` (D-11 придётся пересмотреть) или явно записать в doc `ResponseBody::Html`, что интерпретация задаётся заголовком `Content-Type`, а не вариантом.

### IN-02: `parse_path` не реэкспортирован из корня, хотя его типы - да

**File:** `crates/sqlx-admin-core/src/lib.rs:22-27`
**Issue:** `Route`, `ParsedPath`, `ParseError` реэкспортированы в корне, а сам parser - нет: потребитель обязан писать `sqlx_admin_core::route::parse_path`. Для фазы, чей контракт - "Route enum + parser", это несимметричный публичный API.
**Fix:** Добавить `pub use route::parse_path;` (или не реэкспортировать типы, оставив всё в `route`).

### IN-03: `Allow` не содержит HEAD, хотя dispatcher считает HEAD допустимым для GET-маршрутов

**File:** `crates/sqlx-admin-core/src/error.rs:132-141` (связано с `panel.rs:47-51`)
**Issue:** `HEAD` мапится в `GET` при проверке allow-list, но `MethodNotAllowed` рендерит `Allow: GET`. RFC 9110 требует перечислять в `Allow` все поддерживаемые методы, а HEAD поддерживается везде, где есть GET.
**Fix:** Добавлять `HEAD` в `Allow`, когда в списке есть `GET` (и обновить тест `method_not_allowed_renders_a_single_method_allow_header`).

### IN-04: `deny.toml`: skip `hashbrown` без version отключает duplicate-детект для всех будущих версий

**File:** `deny.toml:29-32`
**Issue:** `{ crate = "hashbrown" }` без `version` исключает из `multiple-versions = "deny"` любые будущие дубликаты `hashbrown`, а не только пару 0.16/0.17 из sqlx.
**Fix:** Привязать skip к конкретной версии: `{ crate = "hashbrown", version = "=0.16.1" }`.

### IN-05: `docs/development.md` предлагает `docker compose up -d`, но compose-файла нет

**File:** `docs/development.md:75` (то же в `AGENTS.md`, но он не менялся в фазе)
**Issue:** В репозитории отсутствует `docker-compose.yml`, команда из документации не может работать.
**Fix:** Добавить compose-файл в фазе, где появятся DB-тесты, или пометить команду как "upcoming" до этого.

### IN-06: Пустой path после срезания mount-префикса - это 400, а не dashboard

**File:** `crates/sqlx-admin-core/src/route.rs:119-121` (связано с `panel.rs:65`)
**Issue:** `parse_path("")` возвращает `NotAbsolute` → `AdminError::BadRequest`. Adapter, получивший `/admin` без слэша и срезавший префикс, передаст пустую строку - клиент увидит 400 вместо dashboard или 301 на `/admin/`. Документация `AdminRequest.path` (`request.rs:36-37`) требует строку, начинающуюся с `/`, но не говорит, что делать с bare mount point.
**Fix:** Задокументировать в `AdminRequest.path`, что adapter обязан отдавать `/` для bare mount point, либо нормализовать `""` в `/` внутри `parse_path`.

### IN-07: `Route::Row.pk` может содержать декодированные `/` и `\` - будущие ссылки обязаны перекодировать

**File:** `crates/sqlx-admin-core/src/route.rs:34-36` (поведение - `route.rs:178-181`)
**Issue:** `/users/a%2Fb%5Cc` парсится в `Row { pk: "a/b\\c" }` (проверено). Для матчинга это правильно, но когда Phase 3+ начнёт строить из `pk` ссылки и формы, сегмент без повторного percent-encoding развалится на несколько сегментов.
**Fix:** Завести helper (`encode_path_segment`) рядом с будущим link builder'ом и покрыть его round-trip тестом.

### IN-08: `ParsedPath` и `ParseError` не `#[non_exhaustive]`, в отличие от `Route`

**File:** `crates/sqlx-admin-core/src/route.rs:70-98`
**Issue:** `Route` помечен `#[non_exhaustive]`, а два других публичных enum'а контракта - нет. Добавление варианта (`ParseError` почти наверняка вырастет в Phase 3) станет breaking change для downstream match.
**Fix:** Пометить оба `#[non_exhaustive]`.

### IN-09: Base path не проверен в redirect Location (test gap, D-10)

**File:** `crates/sqlx-admin-core/src/panel.rs:195-201` (и `tests/contract.rs:122-139`)
**Issue:** Оба теста redirect используют `AdminConfig::default()` с пустым base path. Единственное место, где `base_path` реально рендерится, - `handle` - не покрыто: probe показывает `/admin/users`, но регрессия пройдёт незамеченной.
**Fix:** Добавить кейс `AdminPanel::new(AdminConfig::new().base_path("/admin"))` → `GET /users/` → `Location: /admin/users`.

---

_Reviewed: 2026-12-20T09:53:03Z_
_Reviewer: the agent (gsd-code-reviewer)_
_Depth: deep_
