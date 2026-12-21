// ESLint flat config - https://eslint.org/docs/latest/use/configure/
// Only development tooling and docs assets are linted; the Rust product
// never depends on Node.js.
import js from "@eslint/js";
import globals from "globals";

export default [
  {
    ignores: [
      "node_modules/**",
      ".claude/**",
      "target/**",
      "vendor/**",
      "docs/_site/**",
      "docs/assets/js/vendor/**",
      "crates/sqlx-admin-core/assets/js/vendor/**",
      "crates/sqlx-admin-core/assets/js/alpine.min.js",
      "package-lock.json",
    ],
  },
  js.configs.recommended,
  {
    files: ["**/*.js", "**/*.mjs", "**/*.cjs"],
    languageOptions: {
      ecmaVersion: "latest",
      sourceType: "module",
      globals: {
        ...globals.browser,
        ...globals.node,
      },
    },
    rules: {
      "eqeqeq": ["error", "always"],
      "no-console": "error",
      "no-var": "error",
      "prefer-const": "error",
      "no-unused-vars": ["error", { argsIgnorePattern: "^_", varsIgnorePattern: "^_" }],
      "no-implicit-globals": "error",
      "no-warning-comments": ["error", { terms: ["fixme"], location: "anywhere" }],
    },
  },
];
