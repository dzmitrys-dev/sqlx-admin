# Pull request

## What changed

<!-- One or two sentences. Link the issue: Closes #123 -->

## Why

<!-- User value, bug, or requirement. -->

## Quality checklist

- [ ] `cargo fmt --all --check`, `cargo clippy --all-targets --all-features -- -D warnings`
      and `cargo test --all-features` pass (or explain why there is no Rust code yet).
- [ ] The same end-to-end HTTP suite passes on both the Axum and Actix-web adapters
      (when the change touches adapters or core request handling).
- [ ] No `.unwrap()` / `.expect()` / `panic!` added to library code.
- [ ] Every identifier taken from HTTP is validated against the schema graph and every
      value is bound with `push_bind`.

## Documentation checklist

- [ ] `README.md` updated (or not affected).
- [ ] `llms.txt` and `docs/llms.txt` updated (or not affected).
- [ ] `docs/*.md` updated (or not affected).
- [ ] `SPEC.md` untouched, or changed with maintainer approval.

## UI checklist (when the change touches UI)

- [ ] Designed through the [ui-ux-pro-max skill](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill).
- [ ] Contrast 4.5:1, visible focus states, 44x44 px touch targets, reduced motion,
      responsive at 375/768/1024/1440 px.

## Security

- [ ] No secrets, credentials, `.env` files or customer data.
- [ ] Security-relevant changes (query building, CSRF, masking, audit) have regression tests.
