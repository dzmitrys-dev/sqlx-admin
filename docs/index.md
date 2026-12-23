---
title: Introduction
description: Drop-in, zero-config Admin UI for Rust (Axum & Actix-web + SQLx).
nav: intro
---

# sqlx-admin

**Drop-in, zero-config Admin UI for Rust (Axum & Actix-web + SQLx). Single binary, zero Node.js, safe by default.**

`sqlx-admin` gives your Rust web application the Django Admin experience without an ORM rewrite:
mount one router and get a secure, server-rendered dashboard to browse, filter, edit and audit your
PostgreSQL records.

> **Independent community crate built for SQLx - not officially affiliated with LaunchBadge or the core SQLx team.**

## Why sqlx-admin

- You already use SQLx with PostgreSQL and Axum or Actix-web.
- You want an internal admin tool, not a second application to deploy.
- You refuse to add Node.js, webpack or Vite to a Rust build.
- You want the same panel for both web frameworks, without duplicating logic.

## What you get

- **Schema introspection** - tables, columns, primary keys, foreign keys and PostgreSQL enums are read from the catalog.
- **Two adapters, one engine** - a framework-agnostic core with thin Axum 0.8 and Actix-web 4 adapters.
- **Server-rendered UI** - Askama templates, Alpine.js interactivity and embedded CSS/assets: one binary.
- **Guardrails** - read-only mode, table/column allow-lists, column masking, CSRF protection and an audit log.
- **Type-aware forms** - uuid, integers, decimals, booleans, text, timestamps, JSON/JSONB and enums.

## What it is not

- Not a web framework, ORM or migration tool - keep your SQLx data layer as it is.
- Not a hosted service - there is no telemetry and nothing to sign up for.
- Not an authentication system - you wire your own auth middleware and inject an `AdminActor`.

## Status

Released: `v0.2.0` on GitHub; crates.io carries `0.1.0` (core, macros, both adapters and the
umbrella) until the next publication. See [Development](development.md) for the toolchain and
the roadmap history.

## Next steps

- [Getting started](getting-started.md) - mount the panel in Axum or Actix-web.
- [Architecture](architecture.md) - how the crates fit together.
- [Security](security.md) - the guardrails and what they do (and do not) protect.
