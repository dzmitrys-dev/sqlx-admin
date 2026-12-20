---
phase: 02-dual-framework-walking-skeleton
reviewed: 2026-12-20T19:50:00Z
depth: deep
files_reviewed: 24
files_reviewed_list:
  - Cargo.toml
  - README.md
  - crates/sqlx-admin-actix/Cargo.toml
  - crates/sqlx-admin-actix/README.md
  - crates/sqlx-admin-actix/src/lib.rs
  - crates/sqlx-admin-actix/tests/loc.rs
  - crates/sqlx-admin-axum/Cargo.toml
  - crates/sqlx-admin-axum/README.md
  - crates/sqlx-admin-axum/src/lib.rs
  - crates/sqlx-admin-axum/tests/loc.rs
  - crates/sqlx-admin-core/src/config.rs
  - crates/sqlx-admin-core/src/panel.rs
  - crates/sqlx-admin-core/src/request.rs
  - crates/sqlx-admin-core/src/response.rs
  - crates/sqlx-admin-e2e/Cargo.toml
  - crates/sqlx-admin-e2e/src/lib.rs
  - crates/sqlx-admin-e2e/tests/actix.rs
  - crates/sqlx-admin-e2e/tests/axum.rs
  - crates/sqlx-admin-e2e/tests/parity.rs
  - deny.toml
  - docs/architecture.md
  - docs/development.md
  - docs/getting-started.md
  - llms.txt
findings:
  critical: 0
  warning: 5
  info: 8
  total: 13
  necessity: 0
status: issues_found
---

# Phase 2: Code Review Report

**Reviewed:** 2026-12-20T19:50:00Z
**Depth:** deep
**Files Reviewed:** 24
**Status:** issues_found

## Summary

Проверены все файлы фазы: оба адаптера (`into_axum_router` / `into_actix_scope`), core-хелперы перевода (`strip_mount`, `AdminRequest::new`, `parse_cookie_pairs`, `MAX_BODY_BYTES`, `ResponseBody::into_bytes`), общий E2E-харнесс с таблицей из 19 кейсов и четырьмя префиксами, parity-тест, LOC-гарды, манифесты, `deny.toml` и синхронизированные docs. Также перечитан `panel.rs` (изменён в этой фазе планом 02-02), поскольку его redirect-логика - часть контракта фазы.

Контракт D-01..D-12 в целом соблюдён: адаптеры не содержат HTML/SQL/маршрутной политики, `AdminRequest.path` всегда относителен mount'а, http 0.2 типы не пересекают границу core, `Content-Type`/`Location` не пересобираются адаптерами, base path рендерится в `Location` и query сохраняется на 301. Отклонение от буквального `Router::nest` (D-03) обосновано и подтверждено: проба показала, что `nest("/admin", ...)` отдаёт 404 на `/admin/`, а `nest_service` - 200, при этом оба адаптера одинаково отвечают на `/admin`, `/admin/` и одинаково отдают 404 на `/adminx`.

Verification, выполненная локально: `cargo test --workspace --all-features` (73 unit + 6 contract + 2+2 LOC + 3 E2E, все green), `cargo clippy --workspace --all-targets --all-features -- -D warnings` (clean), `cargo fmt --all --check` (clean), framework-separation guard (`cargo tree -p sqlx-admin-core -e normal,dev` без `axum`/`actix-web`). `cargo-deny` и `cargo-audit` локально не установлены - эти проверки остаются за CI. Дополнительные пробы: точное совпадение mount-root на обоих фреймворках, `nest` vs `nest_service`, поведение при теле больше лимита, компиляция docs-сниппетов, `Location` при dot-segment/backslash путях.

Critical-находок нет. Основные проблемы: Actix-сниппеты в README/getting-started не компилируются (панель потребляется внутри `Fn`-замыкания), поведение при теле больше `MAX_BODY_BYTES` расходится между адаптерами (Axum молча отправляет пустое тело, Actix - 413), `AdminActor` из extensions (D-11) ни разу не проверен с `Some`, а LOC/logic-free гарды измеряют только `src/lib.rs`.

## Warnings

### WR-01: Actix-сниппеты в документации не компилируются - панель потребляется внутри `Fn`-замыкания

**File:** `README.md:52-53`, `docs/getting-started.md:61-63`
**Issue:** `HttpServer::new` принимает `Fn() -> App` (клонируемое замыкание, вызывается на каждый worker), а `into_actix_scope(self)` потребляет `AdminPanel`. Код `HttpServer::new(move || App::new().service(admin.into_actix_scope("/admin")))` не компилируется: проверено сборкой - `error[E0507]: cannot move out of admin, a captured variable in an Fn closure`. Документация подаёт это как рабочий способ монтирования, и пользователь, повторяющий сниппет, получит ошибку компиляции.
**Fix:** Клонировать панель (она `Clone`) внутри замыкания:
```rust
let server = actix_web::HttpServer::new(move || actix_web::App::new()
    .service(admin.clone().into_actix_scope("/admin")));
```
Тот же фикс в `docs/getting-started.md`.

### WR-02: Тело больше `MAX_BODY_BYTES` обрабатывается по-разному: Axum молча шлёт пустое тело, Actix - 413

**File:** `crates/sqlx-admin-axum/src/lib.rs:75-78`, `crates/sqlx-admin-actix/src/lib.rs:63`, `crates/sqlx-admin-core/src/request.rs:5-13`
**Issue:** В Axum `to_bytes(body, MAX_BODY_BYTES)` при ошибке (лимит или обрыв чтения) превращается в `unwrap_or_default()` - пустой `Vec`, и запрос всё равно уходит в core. В Actix `PayloadConfig` отклоняет тело до хендлера, и клиент получает 413 от фреймворка. Проба: `POST /admin/schema/refresh` с телом 300 000 байт - Axum отвечает `501 Not Implemented` с пустым телом, Actix - `413 Payload Too Large` (`Payload reached size limit`). То есть инвариант «одинаковое поведение» для этого класса запросов не выполняется, а документ `request.rs:8-13` описывает поведение только Axum («the adapter forwards an empty body»). Дополнительно Axum проглатывает и любую ошибку чтения тела, а не только превышение лимита: в Phase 4 (CRUD) форма с большим JSONB-полем молча превратится в пустую запись вместо отказа - риск потери данных.
**Fix:** Не глотать ошибку в Axum: на `Err` возвращать ответ с `413` (тот же статус, что даёт Actix), например через `AdminError::BadRequest`/новый вариант `PayloadTooLarge` в core, чтобы тело и заголовки тоже приходили из core:
```rust
let body_bytes = match to_bytes(body, MAX_BODY_BYTES).await {
    Ok(bytes) => bytes.to_vec(),
    Err(error) => return into_axum_response(AdminError::from(error).into_response()),
};
```
и добавить кейс с oversized-телом в общую таблицу после Phase 4. Как минимум - исправить формулировку в `request.rs` (поведение разных адаптеров разное).

### WR-03: `AdminActor` (D-11) ни разу не проверен с `Some` - регрессия в extraction прошла бы весь suite

**File:** `crates/sqlx-admin-e2e/tests/axum.rs`, `crates/sqlx-admin-e2e/tests/actix.rs`, `crates/sqlx-admin-e2e/tests/parity.rs`
**Issue:** Все 19 кейсов таблицы идут без request extensions, поэтому оба адаптера всегда получают `actor: None`. Ошибка в чтении actor'а (не тот тип extension, забытый `.cloned()`, чтение не из `parts.extensions`) не будет поймана ни одним тестом, хотя D-11 фиксирует это как контракт. На стороне Axum это проверяется тривиально - `Request::builder()...body()` + `request.extensions_mut().insert(AdminActor::new("admin@acme.com"))`; на стороне Actix `TestRequest` 4.24 действительно не даёт инжектить extensions (это честно записано в SUMMARY), но Axum-половина покрыта быть может.
**Fix:** Добавить Axum-тест: собрать запрос с `AdminActor` в extensions и проверить, что он доходит до core (например, через будущий маршрут, эхо-тест в core на `AdminRequest.actor`, или временный тестовый хендлер). Для Actix оставить документированное ограничение.

### WR-04: LOC/logic-free гарды измеряют только `src/lib.rs` - новый модуль адаптера обойдёт оба гарда

**File:** `crates/sqlx-admin-axum/tests/loc.rs:13`, `crates/sqlx-admin-actix/tests/loc.rs:13`
**Issue:** `const SOURCE: &str = include_str!("../src/lib.rs")` - бюджет `< 500` строк и запрещённые маркеры (`<div`, `select * from`, `.route(` и т.д.) проверяются только по одному файлу. Как только адаптер вырастет до `src/convert.rs` или `src/mount.rs` (что правдоподобно в Phase 3+), новые файлы не будут ни посчитаны, ни просканированы, и ADAPT-01/02 будут «зелёными» при реальном нарушении. Дополнительно `mentions_token` не ловит переименованные зависимости: `axum_extra` или `actix_web = { package = "actix-web" }` дают токены `axum_extra`/`actix_web`, не равные `axum`/`actix`.
**Fix:** Обходить каталог `src/` в тесте (например, рекурсивно по `CARGO_MANIFEST_DIR`) и суммировать строки/маркеры по всем `.rs` файлам; для манифеста проверять `line` на вхождение подстроки `axum`/`actix` (или парсить `cargo metadata`), а не только точный токен.

### WR-05: Канонический 301 выдаётся до валидации сегментов - `Location` уходит за пределы mount (и может стать authority-relative)

**File:** `crates/sqlx-admin-core/src/route.rs:126-132` (взаимодействует с `crates/sqlx-admin-core/src/panel.rs:61-70`)
**Issue:** Найдено ещё в 01-REVIEW (WR-01), не исправлено; Phase 2 добавляет к этому query-композицию и заявляет ADAPT-04 «no open redirect». `parse_path` возвращает `Redirect` до percent-decoding и проверки `is_forbidden`, поэтому dot-сегменты проходят: проба через Axum-адаптер даёт `GET //../users` → `301 Location: /../users`, `GET /admin//../users` → `301 Location: /admin/../users` (браузер нормализует в `/users` - за пределами admin-mount). Новая проба: `GET //\evil.com` (root mount) → `301 Location: /\evil.com`; по WHATWG-алгоритму `/\` в начале - это authority-relative форма, то есть браузер, следующий за таким Location, уйдёт на `https://evil.com/`. Практическая эксплуатируемость ограничена: браузер нормализует backslash/dot-сегменты ещё при отправке запроса, поэтому сырой `\` в request-target может прислать только не-браузерный клиент - поэтому это Warning, а не Critical. Но `Location`, способный стать cross-origin, и 301 за пределы mount - реальный дефект hardening'а, и инвариант `redirect_targets_reparse_to_routes` для таких путей не выполняется.
**Fix:** Валидировать сегменты до формирования redirect target (декодировать и прогнать `is_forbidden`, как предлагал 01-REVIEW), либо явно отклонять dot-сегменты и `\`/control-символы при построении canonical path; добавить кейсы `//../users`, `//\evil.com` (и `//users/%ZZ`) в общую таблицу.

## Info

### IN-01: Неиспользуемые dev-dependencies в адаптерах

**File:** `crates/sqlx-admin-axum/Cargo.toml:26-28`, `crates/sqlx-admin-actix/Cargo.toml:29-30`
**Issue:** Единственный тест каждого адаптера - `tests/loc.rs`, который не использует ни `tokio`, ни `tower`; в `src/lib.rs` нет `#[cfg(test)]`-модулей. Лишние dev-deps увеличивают поверхность зависимостей и время сборки тестов.
**Fix:** Удалить `tokio`/`tower` из `sqlx-admin-axum` и `tokio` из `sqlx-admin-actix` (они уже есть там, где реально нужны - в `sqlx-admin-e2e`).

### IN-02: Не покрыт запрос ровно на mount root без trailing slash (`GET /admin`)

**File:** `crates/sqlx-admin-e2e/src/lib.rs:88-117`
**Issue:** Все кейсы строятся как `{base}{path}`, а `path` всегда начинается с `/`, поэтому `/admin` без завершающего слэша в таблице отсутствует. Вручную проверено, что оба адаптера отвечают там `501` (Axum `nest_service` и Actix `web::scope` матчат точный префикс), но регрессия (например, переход на `Router::nest`) пройдёт suite незамеченной.
**Fix:** Добавить кейс с путём `""` (или отдельный запрос на `{base}` без слэша), чтобы таблица покрывала точный mount root.

### IN-03: Запись `"/admin/"` в `mount_prefixes()` - no-op: нормализация выполняется в самом тесте

**File:** `crates/sqlx-admin-e2e/src/lib.rs:76-78`, `crates/sqlx-admin-e2e/tests/axum.rs:59-61`, `crates/sqlx-admin-e2e/tests/actix.rs:39-41`
**Issue:** Тесты делают `AdminConfig::new().base_path(prefix)` и передают уже нормализованный `base` в адаптер, поэтому `"/admin/"` прогоняется ровно как `"/admin"` и ничего не доказывает про нормализацию в адаптере - вопреки комментарию «the last entry proves the normalization». Чтобы проверить именно нормализацию адаптера, надо передать сырой `"/admin/"` в `into_*_router`/`into_actix_scope` и запросить по сырому префиксу.
**Fix:** Либо убрать четвёртую запись как дубль, либо (лучше) вызывать `into_*` с сырым префиксом и проверять, что запросы по нормализованному URL проходят, а `/admin//users` не появляется.

### IN-04: `parity.rs` молча усекает сравнение, если один из runner'ов вернул меньше наблюдений

**File:** `crates/sqlx-admin-e2e/tests/parity.rs:124`
**Issue:** `cases().iter().zip(axum.into_iter().zip(actix))` - `zip` останавливается на коротком итераторе; если runner когда-нибудь начнёт фильтровать или падать раньше кейса, оставшиеся кейсы просто не сравнятся, а тест останется зелёным.
**Fix:** Добавить `assert_eq!(axum.len(), cases().len()); assert_eq!(actix.len(), axum.len());` перед сравнением (или использовать `zip_eq`-аналог).

### IN-05: `docs/architecture.md` неточно описывает зависимости `sqlx-admin-e2e`

**File:** `docs/architecture.md:20`
**Issue:** Таблица говорит «both adapters + core (dev-dependencies)», но в `crates/sqlx-admin-e2e/Cargo.toml` сам адаптеры - dev-dependencies, а `sqlx-admin-core` - обычная зависимость (он нужен lib'у харнесса).
**Fix:** «both adapters (dev-dependencies) + core».

### IN-06: `llms.txt` утверждает, что репозиторий содержит только спецификацию и документацию

**File:** `llms.txt:9`
**Issue:** «this repository currently contains the specification and documentation» - устарело: в репозитории уже есть реализованный workspace (core, два адаптера, e2e, macros). Файл в этой фазе правился (строка 14), но эта строка осталась.
**Fix:** Сформулировать как «pre-release: the workspace is built in phases; no crates are published yet» без утверждения, что кода нет.

### IN-07: Таблица не наблюдает заголовки и cookies запроса, а `Observed` - `Set-Cookie`

**File:** `crates/sqlx-admin-e2e/src/lib.rs:119-135, 175-196`
**Issue:** Oracle строит `AdminRequest` с пустым `HeaderMap` и без cookies, тогда как adapter-запросы всегда несут заголовки фреймворка; `Observed` же не включает `Set-Cookie`. Сейчас core заголовки почти не читает, но когда Phase 3 добавит CSRF/cookies, расхождение перевода заголовков между адаптерами не будет видно. По D-06 набор из пяти полей - сознательное решение, поэтому это Info, а не Warning.
**Fix:** Позже расширить `Case` заголовками (Cookie) и `Observed` - `Set-Cookie`; сейчас достаточно записать это ограничение в doc харнесса.

### IN-08: Root mount возвращает router с fallback - `merge` в приложение со своим fallback паникует

**File:** `crates/sqlx-admin-axum/src/lib.rs:52-54`
**Issue:** При `into_axum_router("")` возвращается `Router` с кастомным fallback. `Router::merge` в axum 0.8 паникует при слиянии двух роутеров, у обоих из которых есть кастомный fallback (`Cannot merge two Routers that both have a fallback`). Пользователь, смонтировавший панель в корень и имеющий свой fallback в приложении, получит панику на старте.
**Fix:** Документировать это в методе (или предложить `fallback_service` в доке), либо для root mount использовать `fallback_service`-совместимую форму.

---

_Reviewed: 2026-12-20T19:50:00Z_
_Reviewer: the agent (gsd-code-reviewer)_
_Depth: deep_
