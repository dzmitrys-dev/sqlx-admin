---
phase: "07"
slug: "extensibility-custom-views-dashboards-and-row-actions"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-23"
---

# Phase 07 — Security

> Per-phase security contract: threat register, accepted risks, and audit trail.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| request data -> kit helpers | Untrusted request-derived text crosses into Rust-built HTML | Escaped HTML strings |
| custom view handler -> panel shell | Developer-authored HTML is trusted by contract | Trusted markup |
| registered action metadata -> HTML | Labels and confirm messages are developer strings but may embed data | HTML attributes / JS |
| browser state -> destructive request | Armed state decides whether a destructive request is sent | UI state |
| widget handler -> dashboard HTML | Widget output is developer-authored HTML | Trusted markup |
| request -> widget SQL | Table names used by declarative widgets come from developer config, validated by the graph | Quoted identifiers |
| action handler -> database | Developer SQL and typed writes cross into storage | Mutations |
| request -> audit trail | The actor and masked policy come from the request/config, not the handler | Attribution / redacted JSON |
| browser form -> bulk dispatcher | Selected keys and the CSRF token are untrusted input | Primary keys / CSRF token |
| dispatcher -> handler | Only graph-validated, decoded keys may cross | Decoded primary keys |
| database value -> renderer | Cell values may be masked; the renderer must never see the raw secret | Masked cells |
| renderer -> page HTML | Renderer output enters the page unescaped by the template | Typed `Html` only |
| documented API -> developer code | A wrong doc becomes a wrong integration | API docs |
| e2e oracle -> adapter assertions | The oracle must be the same config as the adapters or parity is meaningless | Test config |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| T-07-01 | Tampering | `ext/kit.rs` HTML construction | high | mitigate | `Html::text` escapes via Askama's own escaper (`ext/kit.rs:27-34`); `Html::raw` is the only, documented trusted door (`ext/kit.rs:36-44`); hostile-input tests cover tags, quotes, ampersands (`ext/kit.rs:223-329`) | closed |
| T-07-02 | Tampering | `ViewContext::render_template` | medium | mitigate | Name resolves only against `config.template_named` (`ext.rs:335-344`, `config.rs:316-318`); unknown name is `AdminError::Internal`, never a path lookup; test `an_unknown_template_name_is_a_typed_error` (`ext/registry.rs:245-250`) | closed |
| T-07-03 | Tampering | armed row action | medium | mitigate | One shared armed id with no auto-timeout (`assets/js/admin.js:63-80`); two taps + busy guard (`admin.js:98-114`); reset on Escape / outside click / focus loss (`templates/action.html:2`, `templates/detail.html:30`) | closed |
| T-07-04 | Spoofing | no-JS fallback | low | accept | Native `confirm()` attribute stays in place without JS (`templates/action.html:5,10`) and is stripped only once the arm takes over (`admin.js:108-112`) - documented as accepted risk AR-07-01 | closed (accepted) |
| T-07-05 | Tampering | widget/chart HTML output | high | mitigate | Widget bodies are typed `Html` (`ext/widget.rs:151,288-296`); template inserts only that value with `|safe` (`templates/dashboard.html:16,23,30`); hostile chart label test (`ext/chart.rs:350-361`) and badge escaping test (`ext/kit.rs:288-296`) | closed |
| T-07-06 | Denial of service | declarative counter widgets | medium | mitigate | Approximate `reltuples` by default, one short query per widget (`ext/widget.rs:354-369`); exact `count(*)` is the explicit, documented opt-in `counter_exact` (`ext/widget.rs:231-238`) | closed |
| T-07-07 | Elevation of privilege | `write`/typed ops from a GET action | high | mitigate | `authorize_write` checks read-only first, then POST (`ext.rs:720-735`, `ext.rs:1247-1254`); transaction helpers re-check read-only (`ext.rs:1380,1408`); DB-backed test `a_get_action_cannot_write` (`tests/ext.rs:203-250`) plus unit tests (`ext.rs:1657-1674`) | closed |
| T-07-08 | Information disclosure | typed update of a masked column | high | mitigate | Shared `reject_masked_write` runs before SQL (`ext.rs:753,773,1174,1194,1341`); DB-backed test proves `AdminError::MaskedColumn` and unchanged value (`tests/ext.rs:304-351`) | closed |
| T-07-09 | Repudiation | audit attribution | medium | mitigate | Audit helper takes the actor from the request and redacts masked values (`query/audit.rs:128-147`); typed ops reuse the audited write path; raw `write()` SQL documented as audited only through `ctx.audit` (`docs/extensibility.md:285-290,328`); DB-backed test `audit_helper_writes_one_attributed_masked_row` (`tests/ext.rs:391-449`) | closed |
| T-07-10 | Spoofing | bulk POST | high | mitigate | `authorize_mutation` (read-only first, then HMAC CSRF verify) runs before key decoding (`panel.rs:462-464,724-739`); the route allows POST only (`route.rs:450-456`) | closed |
| T-07-11 | Tampering | submitted selection keys | high | mitigate | Every key decoded by `PrimaryKey::decode` and arity-checked against the graph-owned table before the handler (`panel.rs:480-501`); table resolved through `SchemaGraph` (`panel.rs:449`); property-style codec tests (`query/primary_key.rs:212+`) | closed |
| T-07-12 | Tampering | renderer HTML output | high | mitigate | Renderers return `Html` (`ext.rs:1297-1310`); templates insert only that typed value with `|safe` (`templates/list.html:110`, `templates/detail.html:20`); escaped/raw behavior covered by the kit tests (`ext/kit.rs:223-241`) | closed |
| T-07-13 | Information disclosure | masked column through a renderer | high | mitigate | Masking runs before the renderer lookup (`query/list.rs:104-111`, `query/detail.rs:104-131`); sentinel-never-renders test (`tests/query.rs:774-813`); detail renderer masked-cell test (`query/detail.rs:334`) | closed |
| T-07-14 | Tampering | documentation and demo snippets | low | mitigate | Demo compile-checked with `cargo build -p axum-saas-demo` (passes); docs mirror the demo (`docs/extensibility.md`); markdownlint config present (`.markdownlint-cli2.jsonc`) | closed |
| T-07-15 | Spoofing | e2e oracle vs adapter config | medium | mitigate | A single `extension_config()` is used by the oracle and both adapter panels (`e2e/src/lib.rs:79,273,290`; `tests/parity.rs:49,177`; `tests/axum.rs:28,82`; `tests/actix.rs:27,79`) | closed |
| T-07-SC | Tampering | cargo installs | high | mitigate | No new dependency this phase: no `Cargo.toml`/`Cargo.lock` change in any phase-07 commit | closed |

*Status: open · closed · open — below high threshold (non-blocking)*
*Severity: critical > high > medium > low — only open threats at or above workflow.security_block_on (`high`) count toward threats_open*
*Disposition: mitigate (implementation required) · accept (documented risk) · transfer (third-party)*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| AR-07-01 | T-07-04 | Without JavaScript the two-tap arm is unavailable and the native `confirm()` attribute is the only confirmation step - weaker than the arm, but still a confirmation before the destructive request. The arm UX requires JavaScript by design. | Phase 07 plan author (07-02-PLAN.md disposition: accept) | 2026-12-23 |

*Accepted risks do not resurface in future audit runs.*

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-23 | 16 | 16 | 0 | gsd-security-auditor |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-12-23
