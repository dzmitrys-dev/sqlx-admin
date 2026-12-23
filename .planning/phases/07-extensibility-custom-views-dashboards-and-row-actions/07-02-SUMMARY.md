---
phase: 07-extensibility-custom-views-dashboards-and-row-actions
plan: 02
subsystem: ui
tags: [alpine-js, arm-confirmation, row-actions, accessibility, live-region]

# Dependency graph
requires:
  - phase: 06
    provides: the shipped extension surface (RowAction, ActionView, action.html, the record Delete arm)
provides:
  - Arm data on ActionView (id, armed_label, arm) emitted for danger actions only
  - armedAction Alpine store plus a per-button component for GET links and POST forms
  - One shared armed state across row actions and the record Delete arm
  - .sr-only utility, armed pill styles and reduced-motion handling
affects: [07-07 docs, any later action surface]

# Actuals (#2632) - same chars/4 scale as the plan estimate, measured from the realized diff.
actuals:
  tokens: 4307
  tasks: 3
  commits: 3

tech-stack:
  added: []
  patterns:
    - "One Alpine store owns the single armed id and the live-region announcement; per-button components only read and write it"
    - "Arm strips the native confirm attributes once JavaScript takes over, so the no-JS path is untouched"

key-files:
  created: []
  modified:
    - crates/sqlx-admin-core/src/ui/templates.rs
    - crates/sqlx-admin-core/templates/action.html
    - crates/sqlx-admin-core/templates/layout.html
    - crates/sqlx-admin-core/assets/js/admin.js
    - crates/sqlx-admin-core/assets/css/admin.css
    - crates/sqlx-admin-core/templates/detail.html
    - docs/frontend.md
    - docs/interactions.md

key-decisions:
  - "The arm reads both labels from data attributes (data-armed-label, data-idle-label) instead of interpolating Rust strings into JS expressions: Askama escapes for HTML, not for JavaScript, so an apostrophe in a label would otherwise break the x-text expression"
  - "cancel() only clears the store when this component owns the armed id - a document-level outside-click on an unarmed wrapper must not disarm another control (the literal plan snippet would, because outside handlers run after the button's own handler)"
  - ".sr-only uses clip-path: inset(50%) because stylelint's property-no-deprecated rejects clip: rect(...); the lint policy stays untouched"
  - "A busy flag swallows the second tap of a rapid double click so a POST action cannot submit twice (interactions.md resilience rule)"
  - "The armedAction component has no reduceMotion property: this control has no JS-driven motion, CSS owns the reduced-motion transition"

patterns-established:
  - "Danger controls arm through the armedAction store; a component never keeps its own armed boolean"

requirements-completed: [DATA-02]

coverage:
  - id: D1
    description: "A danger row action renders the arm wrapper with its id, armed label, aria-pressed and all three disarm routes (Escape, outside click, focus loss); a neutral action renders none of it"
    requirement: DATA-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/templates.rs#ui::templates::tests::danger_actions_render_the_arm_bindings"
        status: pass
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/templates.rs#ui::templates::tests::neutral_actions_render_without_arm_bindings"
        status: pass
    human_judgment: false
  - id: D2
    description: "Hostile action label and confirm text stay escaped in the label, the armed label and the native confirm attribute"
    requirement: DATA-02
    verification:
      - kind: unit
        ref: "crates/sqlx-admin-core/src/ui/templates.rs#ui::templates::tests::hostile_action_labels_render_escaped"
        status: pass
    human_judgment: false
  - id: D3
    description: "Arming feels right: one armed control per page (Delete included), label and colour swap in place, Escape/outside click/focus loss reset it, no double confirm, no-JS still submits"
    requirement: DATA-02
    verification: []
    human_judgment: true
    rationale: "The workspace has no JavaScript test harness; armed-state reset and the visual settle are listed as manual-only in 07-VALIDATION.md"

duration: 6min
completed: 2026-12-23
status: complete
plan_head_before: af7528bcf89cccd689fadee52528d116a8e9db4d
plan_head_after: 671590bdadb0bbf61b68e6daeb015a1685469aad
---

# Phase 7 Plan 02: Arm Confirmation for Danger Row Actions Summary

**Two-tap inline arm for danger row actions, sharing one page-wide armed state with the record Delete arm and announcing the label swap through a hidden live region**

## Performance

- **Duration:** 6 min (commit span)
- **Started:** 2026-12-23T08:18:02Z
- **Completed:** 2026-12-23T08:22:38Z
- **Tasks:** 3
- **Files modified:** 8

## Accomplishments
- `ActionView` carries `id`, `armed_label` and `arm`, emitted only for danger-styled actions; neutral actions keep byte-identical markup
- `action.html` wraps danger GET links and POST forms in an `armedAction` component with Escape, outside-click and focus-loss disarm routes, keeping the real form/link and native `confirm()` as the no-JS path
- `Alpine.store("armedAction")` owns the single armed id plus the announcement; `recordActions` sources its armed state from it, so Delete and row actions can never be armed together
- `layout.html` renders one `role="status"` live region hidden with the new `.sr-only` utility; armed pill styles reuse `--destructive` with a reduced-motion opt-out
- Render tests prove the arm is danger-only and that hostile labels stay escaped

## Task Commits

Each task was committed atomically:

1. **Task 1: Arm data on ActionView and arm markup in action.html** - `b240557` (feat)
2. **Task 2: Shared armed-action store, per-button component and styles** - `ecd53f9` (feat)
3. **Task 3: Render tests: arm only on danger, hostile labels escaped** - `671590b` (test)

**Plan metadata:** the SUMMARY/STATE/ROADMAP commit that follows this file.

_No TDD commits: no task in 07-02-PLAN.md carries `tdd="true"`._

## Files Created/Modified
- `crates/sqlx-admin-core/src/ui/templates.rs` - `ActionView` arm fields, `for_row` id/armed-label derivation, three render tests
- `crates/sqlx-admin-core/templates/action.html` - arm wrapper, data attributes, disarm bindings, armed control bindings for both shapes
- `crates/sqlx-admin-core/templates/layout.html` - the shared polite live region
- `crates/sqlx-admin-core/assets/js/admin.js` - `armedAction` store and component; `recordActions` moved onto the store
- `crates/sqlx-admin-core/assets/css/admin.css` - `.action-arm`, `.button--danger-armed`, disabled state, reduced-motion rule, `.sr-only`
- `crates/sqlx-admin-core/templates/detail.html` - outside-click and focus-loss cancel on the record actions
- `docs/frontend.md` - arm states, tokens, shared store, breakpoints
- `docs/interactions.md` - the danger row action surface row; Delete row updated

## Decisions Made
- Labels reach the arm through data attributes, not interpolated JS strings: HTML escaping is not JavaScript escaping.
- Ownership-guarded cancel keeps the single-armed invariant when document-level outside handlers fire after another control armed.
- `clip-path: inset(50%)` replaces the deprecated `clip` so the stylelint policy is not loosened.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Outside-click could disarm the control that just armed**
- **Found during:** Task 2 (shared store)
- **Issue:** The plan's literal `cancel() { this.$store.armedAction.cancel(); }` combined with document-level `@click.outside` means: arming button B runs B's handler first, then A's outside handler clears the store - B is disarmed immediately whenever A was armed.
- **Fix:** `cancel()` clears the store only when this component owns the armed id; `recordActions.cancel` keeps its local token/blur/busy reset and clears the store only when armed.
- **Files modified:** `crates/sqlx-admin-core/assets/js/admin.js`
- **Verification:** reasoning over handler order plus `npm run lint`; runtime behavior is in the manual-only row of 07-VALIDATION.md.
- **Committed in:** `ecd53f9`

**2. [Rule 1 - Bug] Interpolated labels would break on apostrophes**
- **Found during:** Task 1 (`x-text` span)
- **Issue:** `x-text="armed ? '{{ action.armed_label }}' : '{{ action.label }}'"` is decoded by the HTML parser before Alpine evaluates it, so a label containing `'` becomes a JS syntax error. Askama escapes for HTML, not JS.
- **Fix:** the wrapper carries `data-armed-label` and an added `data-idle-label`; the expression is `armed ? armedLabel : idleLabel` with no server text inside JS.
- **Files modified:** `crates/sqlx-admin-core/templates/action.html`, `crates/sqlx-admin-core/assets/js/admin.js`
- **Verification:** `cargo test -p sqlx-admin-core --lib templates` (hostile-label test).
- **Committed in:** `b240557` (markup) and `ecd53f9` (component)

**3. [Rule 3 - Blocking] stylelint rejects the deprecated `clip` property**
- **Found during:** Task 2 (`npm run lint`)
- **Issue:** `property-no-deprecated` errors on `clip: rect(0, 0, 0, 0)` in the new `.sr-only` utility.
- **Fix:** `clip-path: inset(50%)`, the modern equivalent; no rule was disabled.
- **Files modified:** `crates/sqlx-admin-core/assets/css/admin.css`
- **Verification:** `npm run lint` clean.
- **Committed in:** `ecd53f9`

**4. [Rule 2 - Missing Critical] Duplicate POST submission on a double click**
- **Found during:** Task 2 (tap handler)
- **Issue:** After arming, a rapid second and third click could submit a destructive POST twice.
- **Fix:** a `busy` flag set on the committing tap prevents the default of any further tap.
- **Files modified:** `crates/sqlx-admin-core/assets/js/admin.js`
- **Verification:** `npm run lint`.
- **Committed in:** `ecd53f9`

**5. [Rule 3 - Blocking] Clippy denied `map_unwrap_or`**
- **Found during:** Task 1 commit hook.
- **Issue:** `map(...).unwrap_or_else(...)` on `Option` is denied by the workspace lints.
- **Fix:** `map_or_else(...)`.
- **Files modified:** `crates/sqlx-admin-core/src/ui/templates.rs`
- **Verification:** `cargo clippy --workspace --all-targets --all-features -- -D warnings` via the commit hook.
- **Committed in:** `b240557`

**6. [Rule 1 - Bug] Dead `reduceMotion` property**
- **Found during:** Task 2
- **Issue:** The sketched component declared `reduceMotion` but the arm has no JS-driven motion to skip; CSS owns the reduced-motion transition.
- **Fix:** omitted the property.
- **Files modified:** `crates/sqlx-admin-core/assets/js/admin.js`
- **Committed in:** `ecd53f9`

---

**Total deviations:** 6 auto-fixed (3 bugs, 1 missing critical, 2 blocking)
**Impact on plan:** All fixes keep the planned behavior working under real handler ordering and the repo's lint policy. No scope creep; no file outside the plan's scope was touched.

## Issues Encountered
- `gsd_run` is not available in this environment, so the STATE.md/ROADMAP.md bookkeeping was done by hand in the same shapes the state handlers produce (`state advance-plan`, `update-progress`, `record-metric`, `add-decision`, `roadmap update-plan-progress`).

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- The arm surface is ready for 07-07's docs and e2e parity work; any later action surface should reuse the `armedAction` store rather than per-button booleans.
- Armed-state reset and the visual settle remain in the manual-only table of 07-VALIDATION.md (no JS test harness in the workspace).

---
*Phase: 07-extensibility-custom-views-dashboards-and-row-actions*
*Completed: 2026-12-23*
