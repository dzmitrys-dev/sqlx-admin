---
phase: 02-dual-framework-walking-skeleton
generated: 2026-12-20T11:30:00Z
review: 02-REVIEW.md
findings:
  total: 13
  critical: 0
  warning: 5
  info: 8
  open: 13
  fixed: 0
  skipped: 0
  deferred: 0
---

# Phase 2 - Code Review Disposition

| ID | Severity | Title | Disposition | Source |
|----|----------|-------|-------------|--------|
| WR-01 | warning | Actix-сниппеты в документации не компилируются - панель потребляется внутри `Fn`-замыкания | open | |
| WR-02 | warning | Тело больше `MAX_BODY_BYTES` обрабатывается по-разному: Axum молча шлёт пустое тело, Actix - 413 | open | |
| WR-03 | warning | `AdminActor` (D-11) ни разу не проверен с `Some` - регрессия в extraction прошла бы весь suite | open | |
| WR-04 | warning | LOC/logic-free гарды измеряют только `src/lib.rs` - новый модуль адаптера обойдёт оба гарда | open | |
| WR-05 | warning | Канонический 301 выдаётся до валидации сегментов - `Location` уходит за пределы mount (и может стать authority-relative) | open | |
| IN-01 | info | Неиспользуемые dev-dependencies в адаптерах | open | |
| IN-02 | info | Не покрыт запрос ровно на mount root без trailing slash (`GET /admin`) | open | |
| IN-03 | info | Запись `"/admin/"` в `mount_prefixes()` - no-op: нормализация выполняется в самом тесте | open | |
| IN-04 | info | `parity.rs` молча усекает сравнение, если один из runner'ов вернул меньше наблюдений | open | |
| IN-05 | info | `docs/architecture.md` неточно описывает зависимости `sqlx-admin-e2e` | open | |
| IN-06 | info | `llms.txt` утверждает, что репозиторий содержит только спецификацию и документацию | open | |
| IN-07 | info | Таблица не наблюдает заголовки и cookies запроса, а `Observed` - `Set-Cookie` | open | |
| IN-08 | info | Root mount возвращает router с fallback - `merge` в приложение со своим fallback паникует | open | |

Legend: `open` - not yet triaged · `fixed` - addressed in code · `skipped` - consciously not fixing · `deferred` - moved to a later phase (state the reason in Source).
