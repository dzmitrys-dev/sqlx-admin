---
title: Contributing
description: How to contribute code, docs and UI work to sqlx-admin.
nav: contributing
---

# Contributing

Thanks for helping. This project is documentation-first and spec-driven: read
`SPEC.md` and `AGENTS.md` in the repository before writing code.

## Ground rules

- `SPEC.md` is the contract. Open an issue before changing scope, crate names
  or the public API.
- Rust 1.94+, edition 2024. `cargo fmt`, `cargo clippy -D warnings` and
  `cargo test` must pass.
- No Node.js, npm, webpack or Vite in the product build.
- Never interpolate request data into SQL; identifiers are allowlisted
  against the schema graph and values are bound.

## Quality gates

Every surface is linted in CI. Locally:

```shell
npm install
scripts/lint.sh        # all linters available on your machine
npm run hooks          # optional: run the same checks as git hooks
```

The full matrix lives in [Development](development.md#quality-gates). A pull request is not
mergeable while any linter fails; fix the cause instead of suppressing the rule.

## Documentation contract

A change is not done until its documentation is updated in the same pull
request:

| File | Update when |
| --- | --- |
| `README.md` | User-visible behavior, quickstart or status changes. |
| `llms.txt` | Repository entry points, crates or docs pages change. |
| `docs/llms.txt` | Published docs pages change. |
| `docs/*.md` | The topic of your change is documented there. |
| `docs/_data/navigation.yml` | You add a docs page. |
| `SPEC.md` | Only with maintainer approval. |

Both `llms.txt` files follow the [llms.txt specification](https://llmstxt.org):
an H1, a one-line blockquote summary, an optional `Base URL:` line, and H2
sections of `[name](url): notes`.

## UI contributions

All UI work - admin templates, docs site, demo pages, design tokens,
accessibility reviews - goes through the
[ui-ux-pro-max skill](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill):

```shell
npx ui-ux-pro-max-cli init --ai claude
```

Before opening a UI pull request, run its pre-delivery checklist: 4.5:1
contrast, visible focus states, 44x44 px touch targets,
`prefers-reduced-motion`, and layouts at 375/768/1024/1440 px. Record durable
design decisions in [Frontend & UI](frontend.md).

## Adding a docs page

1. Create `docs/my-topic.md` with front matter:

   ```yaml
   ---
   title: My topic
   description: One sentence for search engines and agents.
   nav: my-topic
   ---
   ```

2. Add it to `docs/_data/navigation.yml`.
3. Add it to `docs/llms.txt` and `llms.txt`.
4. Preview locally with `cd docs && bundle exec jekyll serve`.

Use relative links between pages (`[Security](security.md)`) - the
`jekyll-relative-links` plugin rewrites them for the site, and they work on
GitHub too.

## Commits and pull requests

- Conventional Commits: `feat:`, `fix:`, `docs:`, `chore:`, `refactor:`,
  `test:`, `build:`, `ci:`.
- Atomic commits; no secrets, no build output.
- PR description: what changed, why, linked issue, and a docs checklist
  (README / llms.txt / docs touched - or why not).
- Be kind. Assume good intent. No harassment, no discrimination.

## Reporting bugs and vulnerabilities

Open a GitHub issue for ordinary bugs with a reproduction. For security
problems, contact the maintainer privately - never a public issue. See
[Security](security.md).

## Maintainer

[Dzmitry Sukhau](https://www.linkedin.com/in/dzmitrys/) -
AI-Native Solution Architect | .NET, Azure, Python, TypeScript, Rust |
Enterprise AI, Cloud Architecture, High-Load Systems.

Other projects: [ferrohex.com](https://ferrohex.com) ·
[softchat.ru](https://softchat.ru).
