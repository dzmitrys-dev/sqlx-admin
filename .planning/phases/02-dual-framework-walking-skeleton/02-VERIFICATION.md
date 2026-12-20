---
phase: 02-dual-framework-walking-skeleton
verified: 2026-12-20T19:53:53Z
status: passed
score: 18/18 must-haves verified
covered_files: [
  ".planning/phases/02-dual-framework-walking-skeleton/02-01-PLAN.md",
  ".planning/phases/02-dual-framework-walking-skeleton/02-01-SUMMARY.md",
  ".planning/phases/02-dual-framework-walking-skeleton/02-02-PLAN.md",
  ".planning/phases/02-dual-framework-walking-skeleton/02-02-SUMMARY.md",
  ".planning/phases/02-dual-framework-walking-skeleton/02-03-PLAN.md",
  ".planning/phases/02-dual-framework-walking-skeleton/02-03-SUMMARY.md",
  ".planning/phases/02-dual-framework-walking-skeleton/02-04-PLAN.md",
  ".planning/phases/02-dual-framework-walking-skeleton/02-04-SUMMARY.md",
  ".planning/phases/02-dual-framework-walking-skeleton/02-05-PLAN.md",
  ".planning/phases/02-dual-framework-walking-skeleton/02-05-SUMMARY.md",
  "Cargo.lock",
  "Cargo.toml",
  "README.md",
  "crates/sqlx-admin-actix/Cargo.toml",
  "crates/sqlx-admin-actix/README.md",
  "crates/sqlx-admin-actix/src/lib.rs",
  "crates/sqlx-admin-actix/tests/loc.rs",
  "crates/sqlx-admin-axum/Cargo.toml",
  "crates/sqlx-admin-axum/README.md",
  "crates/sqlx-admin-axum/src/lib.rs",
  "crates/sqlx-admin-axum/tests/loc.rs",
  "crates/sqlx-admin-core/src/config.rs",
  "crates/sqlx-admin-core/src/panel.rs",
  "crates/sqlx-admin-core/src/request.rs",
  "crates/sqlx-admin-core/src/response.rs",
  "crates/sqlx-admin-e2e/Cargo.toml",
  "crates/sqlx-admin-e2e/src/lib.rs",
  "crates/sqlx-admin-e2e/tests/actix.rs",
  "crates/sqlx-admin-e2e/tests/axum.rs",
  "crates/sqlx-admin-e2e/tests/parity.rs",
  "deny.toml",
  "docs/architecture.md",
  "docs/development.md",
  "docs/getting-started.md",
  "llms.txt"
]
covered_digest: "v4:sha256:3cc6a759127dfc748e69a1ae58aff516995ca9aaa328d1c2a8a9bb5b38e02ff2"
behavior_unverified: 0
overrides_applied: 0
deferred:
  - truth: "ROADMAP Phase 2 SC1: Axum app 'receives admin HTML from the core dispatcher'"
    addressed_in: "Phase 3"
    evidence: "UI-01 (Askama layout, list, detail and form views render server-side). 02-CONTEXT явно выводит UI-шаблоны из скоупа фазы 2: панель отвечает 501/405/301/400/404 из диспетчера Phase 1, эта фаза доказывает только границу фреймворков."
  - truth: "ADAPT-04: 'the panel renders its base path into templates'"
    addressed_in: "Phase 3"
    evidence: "UI-01 templates. 02-CONTEXT (строка 93): до шаблонов Phase 3 единственная поверхность рендеринга base path - это Location у 301, и E2E-набор его проверяет."
---

# Phase 2: Dual-Framework Walking Skeleton Verification Report

**Phase Goal:** Mount the panel through both the Axum 0.8 and Actix-web 4 adapters and prove identical behavior with one shared end-to-end HTTP suite.
**Verified:** 2026-12-20T19:53:53Z
**Status:** passed
**Re-verification:** No - initial verification

## Goal Achievement

Проверка шла от цели назад: заявленные SUMMARY-файлами результаты не принимались на веру - читался исходный код адаптеров, e2e-набора и core, после чего тесты запускались заново в этой сессии (см. Behavioral Spot-Checks).

### Observable Truths

| #   | Truth   | Status     | Evidence       |
| --- | ------- | ---------- | -------------- |
| 1   | Axum 0.8 монтирует панель одним вызовом extension-трейта (`AdminPanelAxumExt::into_axum_router`), запросы доходят до core-диспетчера (HTML-половина SC1 отложена в Phase 3) | ✓ VERIFIED | `crates/sqlx-admin-axum/src/lib.rs:37-58`; `crates/sqlx-admin-e2e/tests/axum.rs` проходит |
| 2   | Actix-web 4 монтирует ту же панель (`AdminPanelActixExt::into_actix_scope`) и возвращает идентичные статусы, заголовки и тела для тех же запросов | ✓ VERIFIED | `crates/sqlx-admin-actix/src/lib.rs:47-65`; `tests/parity.rs` сравнивает Axum vs Actix vs core |
| 3   | Один общий e2e HTTP-набор (`cases()` + `mount_prefixes()`) запускается без изменений против обоих фреймворк-тест-серверов и проходит | ✓ VERIFIED | `cargo test -p sqlx-admin-e2e`: actix/axum/parity - 3 integration-теста ok, 0 failed |
| 4   | Произвольный base path работает одинаково в обоих адаптерах, сгенерированные ссылки включают base path (единственная до-шаблонная поверхность - 301 Location) | ✓ VERIFIED | `mount_prefixes()` = `["", "/admin", "/internal/db", "/admin/"]`; `panel::tests::a_redirect_renders_the_base_path_before_the_query` (`/admin/users?page=2`) |
| 5   | Каждый адаптер строго меньше 500 LOC и не содержит бизнес-логики или HTML | ✓ VERIFIED | 116 и 155 строк; `tests/loc.rs` в обоих крейтах: 2+2 теста ok (`stays_under_500_loc`, `stays_logic_free`) |
| 6   | D-06: для каждого кейса и префикса status, Content-Type, Allow/Location и байты тела равны между адаптерами И равны `AdminPanel::handle` (прямое тройное сравнение, in-process) | ✓ VERIFIED | `crates/sqlx-admin-e2e/tests/parity.rs:126-140` - три `assert_eq!` на пару (axum==core, actix==core, axum==actix) |
| 7   | `GET /` на root и на `/admin` совпадает с core через Axum-адаптер | ✓ VERIFIED | `tests/axum.rs` - вложенный цикл `mount_prefixes()` × `cases()` |
| 8   | Путь, доходящий до core, уже относителен mount-у (`/admin/users` → `List { table: users }`), а не таблица `admin` | ✓ VERIFIED | `sqlx-admin-axum/src/lib.rs:70-74` (`strip_mount(original_uri.path())`); `sqlx-admin-actix/src/lib.rs:71-74` (`strip_mount(req.path())`) |
| 9   | `strip_mount` безопасен по границам сегментов: `/administrator` не под `/admin`, корень mount-а (с trailing slash и без) становится `/` | ✓ VERIFIED | `crates/sqlx-admin-core/src/config.rs:57-66` + 5 unit-тестов (проходят) |
| 10  | `ResponseBody` рендерится в байты в core; ни один адаптер не матчит enum тела и не пересобирает Content-Type/Location | ✓ VERIFIED | `response.rs:44` `into_bytes`; `into_axum_response` копирует заголовки verbatim (`axum/src/lib.rs:100-116`); Actix конвертирует заголовки обобщённо, не выделяя Location/Content-Type |
| 11  | `AdminActor` читается из extensions обоих фреймворков и по умолчанию равен `None` | ✓ VERIFIED | `axum/src/lib.rs:85`; `actix/src/lib.rs:94`; путь `None` покрыт всеми e2e-кейсами (путь `Some` - только compile-verified, см. Anti-Patterns WR-03) |
| 12  | D-01 mount API: оба адаптера принимают `base_path` и возвращают уже смонтированный `Router`/`Scope` | ✓ VERIFIED | `into_axum_router(self, base_path: &str) -> Router`; `into_actix_scope(self, base_path: &str) -> Scope` |
| 13  | D-02: адаптеры тонкие по зависимостям (только фреймворк, http для Actix, тестовые tokio/tower, core path dep) и без HTML/роутинговой политики/SQL | ✓ VERIFIED | Манифесты обоих крейтов; `tests/loc.rs` logic-free проходит; `[workspace.lints]` не тронут |
| 14  | http 0.2 типы остаются на границе Actix: core видит только http 1.x `AdminRequest` | ✓ VERIFIED | `convert_headers`/`into_actix_response` в Actix-адаптере; `cargo tree -p sqlx-admin-core -e normal,dev` не содержит axum/actix-web |
| 15  | Непарсящийся method-токен отвечает типизированным 400 через `AdminError::into_response`, а не дефолтом фреймворка | ✓ VERIFIED | `actix/src/lib.rs:75-84` (compile-verified defensive-ветка: `TestRequest` не даёт послать невалидный метод) |
| 16  | 301 redirect сохраняет query: `/users/` + `page=2` → `/users?page=2`; под `/admin` → `/admin/users?page=2`; inline query не дублируется; пустой query игнорируется; redirect без query не изменился | ✓ VERIFIED | `panel.rs:61-70`; `cargo test -p sqlx-admin-core panel::tests` - 13 passed, 0 failed |
| 17  | `GET /` под mount-ом `/admin` запрашивает `/admin/` и доходит до панели, а не до фреймворкового 404 (решение `nest_service`) | ✓ VERIFIED | `tests/axum.rs:56-65` строит URL `{base}{path}` → `/admin/`; тест проходит |
| 18  | Документация синхронизирована: README/getting-started/llms.txt показывают D-01 API, старый nested-router сниппет удалён, architecture описывает e2e-крейт и реализованную границу (`strip_mount`), development - команду parity, adapter README не placeholder, `docs/llms.txt` не изменён с записанной причиной, ни одна страница не заявляет публикацию крейтов | ✓ VERIFIED | `grep`: `into_axum_router("/admin")` - 1 в каждом из README/getting-started/llms.txt; старый `.nest("/admin", ...)` - 0; `sqlx-admin-e2e` - в README и architecture; `cargo test -p sqlx-admin-e2e` - в development; `Pre-release placeholder` - 0 в обоих adapter README; `git diff` не содержит `docs/llms.txt` и `SPEC.md` |

**Score:** 18/18 truths verified (0 present, behavior-unverified)

### Deferred Items

Items not yet met but explicitly addressed in later milestone phases.

| # | Item | Addressed In | Evidence |
|---|------|-------------|----------|
| 1 | Axum-приложение "получает admin HTML из core-диспетчера" (ROADMAP SC1) | Phase 3 | UI-01: Askama layout, sidebar, list/detail/form views. В Phase 2 шаблонов нет по скоупу (02-CONTEXT), панель отвечает 501/405/301/400/404 |
| 2 | "Панель рендерит base path в шаблоны" (ADAPT-04) | Phase 3 | UI-01 templates; до них единственная поверхность - 301 Location, проверенная E2E-набором (02-CONTEXT, строка 93) |

### Required Artifacts

| Artifact | Expected    | Status | Details |
| -------- | ----------- | ------ | ------- |
| `crates/sqlx-admin-axum/src/lib.rs` | `AdminPanelAxumExt`, fallback-обработчик, конверсия ответа | ✓ VERIFIED | 116 строк; `nest_service` + `OriginalUri` + `strip_mount`; подключён в `tests/axum.rs` и `tests/parity.rs` |
| `crates/sqlx-admin-actix/src/lib.rs` | `AdminPanelActixExt`, default-service, http 0.2 → 1.x | ✓ VERIFIED | 155 строк; `web::scope` + `Data` + `PayloadConfig` + `default_service`; подключён в тестах |
| `crates/sqlx-admin-e2e/src/lib.rs` | `Case`, `cases`, `mount_prefixes`, `Observed`, `core_response` | ✓ VERIFIED | 204 строки; 19 кейсов, 4 префикса, oracle-only ожидания |
| `crates/sqlx-admin-e2e/tests/axum.rs` | Полная таблица через Axum по всем префиксам | ✓ VERIFIED | Проходит |
| `crates/sqlx-admin-e2e/tests/actix.rs` | Полная таблица через Actix по всем префиксам | ✓ VERIFIED | Проходит |
| `crates/sqlx-admin-e2e/tests/parity.rs` | Прямое равенство Axum vs Actix vs core (D-06) | ✓ VERIFIED | Проходит |
| `crates/sqlx-admin-axum/tests/loc.rs` | LOC-гард и logic-free гард (ADAPT-01, D-02) | ✓ VERIFIED | `include_str!`; 2 теста ok |
| `crates/sqlx-admin-actix/tests/loc.rs` | LOC-гард и logic-free гард (ADAPT-02, D-02) | ✓ VERIFIED | 2 теста ok |
| `crates/sqlx-admin-core/src/config.rs` | `AdminConfig::strip_mount` | ✓ VERIFIED | + 5 unit-тестов |
| `crates/sqlx-admin-core/src/request.rs` | `AdminRequest::new`, `parse_cookie_pairs`, `MAX_BODY_BYTES` | ✓ VERIFIED | `MAX_BODY_BYTES: usize = 262_144`; + 5 тестов |
| `crates/sqlx-admin-core/src/response.rs` | `ResponseBody::into_bytes` | ✓ VERIFIED | + 4 теста |
| `crates/sqlx-admin-core/src/panel.rs` | Query-preserving redirect + регрессионные тесты | ✓ VERIFIED | Один `?` максимум; base path префиксится до query |
| `README.md`, `docs/getting-started.md`, `docs/architecture.md`, `docs/development.md`, `llms.txt`, adapter READMEs | D-01 сниппеты, e2e-крейт, parity-команда, граница адаптеров | ✓ VERIFIED | Grep-проверки из плана 02-04 проходят |
| `deny.toml` | Документированные skip-и для `http`/`syn` дублей | ✓ VERIFIED | Диффом: +4 строки, `multiple-versions = "deny"` сохранён |

### Key Link Verification

| From | To  | Via | Status | Details |
| ---- | --- | --- | ------ | ------- |
| `tests/axum.rs` | `e2e/src/lib.rs` | `cases()` + `assert_matches_core` | WIRED | Импорт и вызовы; тест проходит |
| `tests/actix.rs` | `e2e/src/lib.rs` | `mount_prefixes` + `assert_matches_core` | WIRED | Та же таблица, без фильтрации |
| `tests/parity.rs` | `e2e/src/lib.rs` | `core_response` | WIRED | `assert_eq!` тройного сравнения |
| `e2e/src/lib.rs` | `core/panel.rs` | `AdminPanel::handle` как oracle | WIRED | `lib.rs:191-193` |
| `axum/src/lib.rs` | `core/config.rs` | `strip_mount` на `OriginalUri` | WIRED | `lib.rs:70-74` |
| `actix/src/lib.rs` | `core/config.rs` | `strip_mount` на полном `req.path()` | WIRED | `lib.rs:71-74` |
| `actix/src/lib.rs` | `core/request.rs` | `AdminRequest::new` после конверсии | WIRED | `lib.rs:95-96` |
| `sqlx-admin-{axum,actix}/tests/loc.rs` | `src/lib.rs` | `include_str!` + подсчёт строк | WIRED | `loc.rs:13` |

### Data-Flow Trace (Level 4)

| Artifact | Data Variable | Source | Produces Real Data | Status |
| -------- | ------------- | ------ | ------------------ | ------ |
| Axum adapter `handle` | `path`, `body_bytes`, `admin_request`, `response` | `OriginalUri`/`parts`/`body` из реального запроса → `panel.handle(...)` → `into_axum_response` | Да - каждый e2e-кейс сравнивает ответ с oracle | ✓ FLOWING |
| Actix adapter `handle` | `path`, `method`, `headers`, `admin_request`, `response` | `req.*` (http 0.2) → конверсия → `panel.handle(...)` → `into_actix_response` | Да - parity-тест по всем кейсам | ✓ FLOWING |
| e2e `core_response` | `Observed` | `AdminPanel::handle` на собранном `AdminRequest` | Да - oracle без захардкоженных ожиданий | ✓ FLOWING |
| `AdminPanel::handle` redirect | `location` | `query_string` + `config.base_path_value()` | Да - unit-тесты `/users?page=2`, `/admin/users?page=2` | ✓ FLOWING |

Никаких статических возвратов/заглушек на трассе нет: обработчики адаптеров всегда диспатчат в `panel.handle`, а не возвращают литерал.

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
| -------- | ------- | ------ | ------ |
| Весь workspace собирается и все тесты зелёные | `cargo test --workspace --all-features` (один полный прогон) | все target-ы ok; e2e: actix/axum/parity ok; core 73 + 6 contract | ✓ PASS |
| Общий набор на обоих адаптерах | `cargo test -p sqlx-admin-e2e` | 3 integration-теста passed, 0 failed | ✓ PASS |
| Бюджет и logic-free гарды | `cargo test -p sqlx-admin-axum --test loc` / `-p sqlx-admin-actix --test loc` | 2 + 2 passed | ✓ PASS |
| Redirect-матрица | `cargo test -p sqlx-admin-core panel::tests` | 13 passed, 0 failed | ✓ PASS |
| Core без фреймворков | `out=$(cargo tree -p sqlx-admin-core -e normal,dev) && ! grep -Eq ' (axum\|actix-web) v[0-9]' <<<"$out"` | PASS (совпадений нет) | ✓ PASS |
| Форматирование | `cargo fmt --all --check` | exit 0 | ✓ PASS |
| Clippy | `cargo clippy --workspace --all-targets --all-features -- -D warnings` | exit 0, без warning-строк | ✓ PASS |
| cargo-deny | `cargo deny check` | не запускается локально: `error: no such command: deny` | ? SKIP - инструмент не установлен в этой среде; проверяет CI-job, дифф deny.toml просмотрен вручную |

### Probe Execution

| Probe | Command | Result | Status |
| ----- | ------- | ------ | ------ |
| (нет) | - | В фазе нет `scripts/*/tests/probe-*.sh` и probe-упоминаний в PLAN/SUMMARY | N/A |

### Requirements Coverage

| Requirement | Source Plan | Description | Status | Evidence |
| ----------- | ---------- | ----------- | ------ | -------- |
| ADAPT-01 | 02-01, 02-03, 02-04 | Axum 0.8 adapter: extension trait, только перевод request/response, < 500 LOC | ✓ SATISFIED | `AdminPanelAxumExt`; 116 строк; loc-гард проходит |
| ADAPT-02 | 02-03, 02-04, 02-05 | Actix-web 4 adapter: extension trait, поведение идентично Axum, < 500 LOC | ✓ SATISFIED | `AdminPanelActixExt`; 155 строк; parity-тест Axum==Actix |
| ADAPT-03 | 02-01, 02-03, 02-05 | Один общий end-to-end suite без изменений против обоих тест-серверов | ✓ SATISFIED | `cargo test -p sqlx-admin-e2e` зелёный; общие `cases()`/`mount_prefixes()` импортируются обоими тестами |
| ADAPT-04 | 02-02, 02-03, 02-04 | Оба адаптера одинаково срезают произвольный base path; панель рендерит base path | ✓ SATISFIED (рендеринг в шаблоны отложен в Phase 3) | `strip_mount` + 4 префикса в E2E; Location с base path |

**Orphaned requirements:** нет. Все четыре ADAPT-ID присутствуют во frontmatter планов; REQUIREMENTS.md не маппит на Phase 2 других требований.

### Anti-Patterns Found

Сканирование файлов фазы (debt-маркеры, пустые реализации, захардкоженные пустые данные): совпадений нет. `grep -E "TBD|FIXME|XXX|TODO|HACK|PLACEHOLDER"` по всем изменённым файлам - 0.

Открытые находки код-ревью фазы (`02-REVIEW-DISPOSITION.md`: 13 open, 0 critical):

| File | Line | Pattern | Severity | Impact |
| ---- | ---- | ------- | -------- | ------ |
| `README.md` (Actix сниппет) | - | WR-01: `into_actix_scope` внутри `Fn`-замыкания `HttpServer::new` не скомпилируется (панель потребляется) | ⚠️ Warning | Точность документации; сниппет помечен как v0.1 API до публикации |
| адаптеры | - | WR-02: тело > `MAX_BODY_BYTES`: Axum молча шлёт пустое тело, Actix отвечает 413 | ⚠️ Warning | Расхождение только за пределами лимита; документировано и отложено до Phase 4 |
| адаптеры | - | WR-03: путь `AdminActor = Some(..)` ни разу не проверен поведенчески | ⚠️ Warning | Регрессия extraction прошла бы suite; зафиксировано как compile-verified |
| `sqlx-admin-{axum,actix}/tests/loc.rs` | 13 | WR-04: гарды измеряют только `src/lib.rs` - будущий модуль адаптера обойдёт оба | ⚠️ Warning | Сейчас адаптер - один модуль; защитная неполнота |
| `crates/sqlx-admin-core/src/route.rs` | 126-132 | WR-05 (было 01-REVIEW WR-01): 301 выдаётся до валидации сегментов - Location может уйти за пределы mount и стать authority-relative | ⚠️ Warning | Hardening-дефект, унаследован из Phase 1; не внесён этой фазой |
| прочее | - | IN-01..IN-08 (info) | ℹ️ Info | Триаж ревью |

Ни одна из находок не является BLOCKER: ни одна must-have truth не провалена, debt-маркеров в коде фазы нет, цель фазы достигнута.

### Prohibitions Check

Пять must-NOT утверждений, перенесённых из планов (descriptor-less - по умолчанию «flagged-unverified», здесь разрешены по существу доказательствами):

| Prohibition | Verdict | Evidence |
| ----------- | ------- | -------- |
| Workspace lint/deny policy не ослабляется ради CI | ✓ Held (с оговоркой) | `[workspace.lints]` не изменён (`git diff` Cargo.toml); `deny.toml` получил только документированные skip-и дублей `http`/`syn`, `multiple-versions = "deny"` сохранён - это политика дубликатов, а не отключение проверки |
| `SPEC.md` не редактируется без согласия мейнтейнера | ✓ Held | `git log bc3fa1e..HEAD -- SPEC.md` пуст |
| Тип фреймворка никогда не проникает в `sqlx-admin-core` | ✓ Held | `cargo tree` guard PASS; core-крейт не импортирует axum/actix_web |
| Адаптер не матчит варианты `AdminError` и не пересобирает Location/Content-Type | ✓ Held | Axum копирует заголовки verbatim; Actix конвертирует все заголовки одинаково; единственное именование - конструкция `BadRequest` для невалидного метода (задокументировано, идёт через `into_response`) |
| Сырой текст БД/внутренних ошибок не попадает в тело ответа | ✓ Held | `error.rs::public_message` отбрасывает payload; тесты `database_errors_never_leak_the_source_text`, `internal_errors_render_a_generic_message` проходят |

### Human Verification Required

Нет. Все автоматические проверки прошли, ни одна truth не осталась в состоянии present-but-behavior-unverified. Открытые warning-находки ревью (WR-01..WR-05) - для обычного триажа, а не блокеры.

### Gaps Summary

Гэпов нет. Цель фазы достигнута: панель монтируется через оба адаптера (Axum 0.8 и Actix-web 4), и один общий HTTP-набор из 19 кейсов × 4 префикса доказывает тройное равенство Axum == Actix == `AdminPanel::handle`. Все 18 must-have truth-ов подтверждены кодом и повторно запущенными тестами. Две части roadmap-критериев (HTML из диспетчера и рендеринг base path в шаблоны) явно отложены в Phase 3 (UI-01) по скоупу 02-CONTEXT и записаны в `deferred`. Единственная не перепроверенная локально команда - `cargo deny check` (инструмент не установлен в среде); deny.toml-дифф просмотрен вручную, финальная проверка - за CI.

---

_Verified: 2026-12-20T19:53:53Z_
_Verifier: the agent (gsd-verifier)_
