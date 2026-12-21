#!/usr/bin/env bash
# Run every linter in the repository.
#
# Missing tools are reported and skipped - CI installs all of them
# (.github/workflows/quality.yml), so a green local run with skips is not
# proof of a green CI run.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

fail=0

run() {
  local name=${1}
  shift
  if command -v "${1}" >/dev/null 2>&1; then
    printf '\n==> %s\n' "${name}"
    "$@" || fail=1
  else
    printf '\n==> %s (skipped: %s not installed)\n' "${name}" "${1}"
  fi
}

run_npx() {
  local name=${1}
  shift
  if [[ -x node_modules/.bin/${1} ]]; then
    printf '\n==> %s\n' "${name}"
    npx --no-install "$@" || fail=1
  else
    printf '\n==> %s (skipped: npm dependencies missing)\n' "${name}"
  fi
}

# ---- Rust -----------------------------------------------------------------
if compgen -G 'crates/*/Cargo.toml' >/dev/null; then
  run "rustfmt" cargo fmt --all --check
  run "clippy" cargo clippy --all-targets --all-features -- -D warnings
  run "cargo test" cargo test --all-features
  run "cargo-deny" cargo deny check
  run "cargo-audit" cargo audit
else
  printf '\n==> rustfmt/clippy/test/deny/audit (skipped: no crates yet - see SPEC.md Phase 1)\n'
fi

# ---- Docs and configuration ----------------------------------------------
run_npx "markdownlint" markdownlint-cli2
run "yamllint" yamllint .
run_npx "taplo fmt" taplo fmt --check
run_npx "taplo lint" taplo lint
run_npx "stylelint" stylelint "docs/assets/css/**/*.css" "crates/sqlx-admin-core/assets/css/**/*.css"
run_npx "eslint" eslint .
run_npx "htmlhint" htmlhint "docs/_layouts/**/*.html"
run "typos" typos
run "shellcheck" shellcheck scripts/*.sh
run "lychee" lychee --config lychee.toml .
run "gitleaks" gitleaks git --no-banner --redact

if [[ "${fail}" -ne 0 ]]; then
  printf '\nLint failed.\n'
  exit 1
fi

printf '\nAll available linters passed.\n'
