---
phase: 01-workspace-foundation-core-contract
generated: 2026-12-20T10:30:00Z
review: 01-REVIEW.md
findings:
  total: 14
  critical: 0
  warning: 5
  info: 9
  open: 14
  fixed: 0
  skipped: 0
  deferred: 0
---

# Phase 1 - Code Review Disposition

| ID | Severity | Title | Disposition | Source |
|----|----------|-------|-------------|--------|
| WR-01 | warning | Канонический redirect выдаётся до валидации сегментов - Location уходит за пределы mount | open | |
| WR-02 | warning | Query string теряется при redirect в реальном adapter-потоке | open | |
| WR-03 | warning | CI-guard CORE-03 не видит feature-gated и build-зависимости | open | |
| WR-04 | warning | У jobs workflow нет timeout-minutes | open | |
| WR-05 | warning | `AdminResponse.cookies` - невалидированные строки для verbatim append | open | |
| IN-01 | info | `AdminResponse::text` кладёт plain text в `ResponseBody::Html` | open | |
| IN-02 | info | `parse_path` не реэкспортирован из корня, хотя его типы - да | open | |
| IN-03 | info | `Allow` не содержит HEAD, хотя dispatcher считает HEAD допустимым для GET-маршрутов | open | |
| IN-04 | info | `deny.toml`: skip `hashbrown` без version отключает duplicate-детект для всех будущих версий | open | |
| IN-05 | info | `docs/development.md` предлагает `docker compose up -d`, но compose-файла нет | open | |
| IN-06 | info | Пустой path после срезания mount-префикса - это 400, а не dashboard | open | |
| IN-07 | info | `Route::Row.pk` может содержать декодированные `/` и `\` - будущие ссылки обязаны перекодировать | open | |
| IN-08 | info | `ParsedPath` и `ParseError` не `#[non_exhaustive]`, в отличие от `Route` | open | |
| IN-09 | info | Base path не проверен в redirect Location (test gap, D-10) | open | |

Legend: `open` - not yet triaged · `fixed` - addressed in code · `skipped` - consciously not fixing · `deferred` - moved to a later phase (state the reason in Source).
