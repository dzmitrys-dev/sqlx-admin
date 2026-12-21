# v0.1.0 release checklist

Everything below is ready except the steps marked **HUMAN**: they need the
maintainer's crates.io token, tag or GitHub access.

## Verified automatically

- [x] `cargo fmt --all --check`
- [x] `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- [x] `cargo test --workspace --all-features` (with and without `DATABASE_URL`)
- [x] `DATABASE_URL=... cargo test -p sqlx-admin-e2e` (DB-backed adapter parity)
- [x] `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps`
- [x] `cargo deny check` and `cargo audit`
- [x] `npm run lint`
- [x] `cargo package -p sqlx-admin-core --list` includes `templates/` and `assets/`
- [x] Both demos boot and answer HTTP against the compose database
- [x] Workspace version is `0.1.0` with every path dependency on `0.1.0`

## Publication order (dependency order)

```shell
cargo publish -p sqlx-admin-core --dry-run
cargo publish -p sqlx-admin-core
cargo publish -p sqlx-admin-macros
cargo publish -p sqlx-admin-axum
cargo publish -p sqlx-admin-actix
cargo publish -p sqlx-admin
```

Wait for each crate to appear on the index before publishing its dependents.
The e2e crate and both demos are `publish = false`.

## HUMAN steps

- [ ] Set the crates.io API token (`cargo login`) and run the publication
      commands above (RELEASE-03).
- [ ] Tag the release: `git tag v0.1.0 && git push origin v0.1.0`.
- [ ] Create the GitHub release for `v0.1.0` with the changelog.
- [ ] Confirm docs.rs builds for all five crates.
- [ ] Run the browser UAT items recorded in the phase verification reports
      (responsive/visual/keyboard checks).
