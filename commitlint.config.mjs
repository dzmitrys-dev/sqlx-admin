// Commit message policy - Conventional Commits.
// https://commitlint.js.org/reference/configuration.html
export default {
  extends: ["@commitlint/config-conventional"],
  rules: {
    "header-max-length": [2, "always", 100],
    "body-max-line-length": [2, "always", 120],
    "footer-max-line-length": [2, "always", 120],
    "type-enum": [
      2,
      "always",
      ["feat", "fix", "docs", "chore", "refactor", "test", "build", "ci", "perf", "revert", "style"],
    ],
    "scope-case": [2, "always", "kebab-case"],
    // Proper nouns (SQLx, Axum, API, ...) make case checks unreliable.
    "subject-case": [0],
    "signed-off-by": [0],
  },
};
