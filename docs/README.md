# docs/

This directory is the source of the sqlx-admin documentation site, published to
GitHub Pages at <https://dzmitrys-dev.github.io/sqlx-admin/>.

## Structure

```text
docs/
├── _config.yml            # Jekyll config: title, baseurl, plugins, pre-release banner
├── _data/navigation.yml   # Sidebar entries - add every new page here
├── _layouts/default.html  # Single layout: topbar, sidebar, content, footer
├── _includes/             # (optional) shared fragments
├── assets/
│   ├── css/style.css      # Design system (ui-ux-pro-max direction)
│   └── favicon.svg
├── llms.txt               # Machine index served at the site root
├── Gemfile                # Local preview only
└── *.md                   # One page per topic
```

## Adding a page

1. Create `topic.md` with `title`, `description` and `nav` front matter.
2. Add it to `_data/navigation.yml`.
3. Add it to `docs/llms.txt` and the repository `llms.txt`.
4. Optionally link it from `404.md` and `index.md`.

## Local preview

```shell
bundle install
bundle exec jekyll serve
# http://localhost:4000/sqlx-admin/
```

## Deployment

`.github/workflows/pages.yml` builds this directory with
`actions/jekyll-build-pages` and deploys it with `actions/deploy-pages` on pushes
to `main`. In the repository settings, set **Pages → Build and deployment →
Source** to **GitHub Actions**.

## Maintenance rules

- Documentation is part of the product: update it in the same PR as code.
- `docs/llms.txt` and the root `llms.txt` must stay in sync.
- Markdown sources are linted: run `npm run lint:md` (or `scripts/lint.sh`) before committing.
- UI changes go through the
  [ui-ux-pro-max skill](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill).
- `pre_release` in `_config.yml` controls the banner; it is off for shipped releases.
