---
title: Interaction disciplines
description: Trigger, anchor and settle rules for every UI surface in sqlx-admin, derived from the open-ui reference collection.
nav: interactions
---

# Interaction disciplines

This page records the interaction rules that apply to every surface in the
admin panel. It is the contract for how a control reacts to input, what stays
anchored while it reacts, and how the final state settles. Rules are derived
from the [open-ui](https://github.com/21ar/open-ui) reference collection
([AI.md](https://github.com/21ar/open-ui/blob/main/AI.md)) and adapted to the
sqlx-admin design tokens and components.

## Reference examples used

Two snippets from open-ui informed the current pass. Later versions of the collection dropped them, so
the links point to a fixed commit:

1. **[Snippets 022 - Delete to Confirm Button Interaction](https://github.com/21ar/open-ui/blob/0e63d334b182ec3337e1aad29063230efdd37017/guides/snippets/022/DESIGN.md)**
   ([video](https://github.com/21ar/open-ui/blob/0e63d334b182ec3337e1aad29063230efdd37017/library/by-app/Five%20Cents/snippets/022-delete-to-confirm-button-interaction/video.mp4),
   [Swift source](https://github.com/21ar/open-ui/blob/0e63d334b182ec3337e1aad29063230efdd37017/library/by-app/Five%20Cents/snippets/022-delete-to-confirm-button-interaction/source.swift)).
   A gray pill reads *Delete*; tapping it blurs the pill for ~80 ms while the
   label swaps to *Confirm*, then sharpens again as a pink pill with a check
   mark. A second tap confirms and the sheet drops away. Tapping the dimmed
   area re-opens the sheet.
2. **[Snippets 017 - Bottom Sheet Detail Expansion Interaction](https://github.com/21ar/open-ui/blob/0e63d334b182ec3337e1aad29063230efdd37017/guides/snippets/017/DESIGN.md)**
   ([video](https://github.com/21ar/open-ui/blob/0e63d334b182ec3337e1aad29063230efdd37017/library/by-app/Family/snippets/017-bottom-sheet-detail-expansion-interaction/video.mp4),
   [Swift source](https://github.com/21ar/open-ui/blob/0e63d334b182ec3337e1aad29063230efdd37017/library/by-app/Family/snippets/017-bottom-sheet-detail-expansion-interaction/source.swift)).
   A bottom sheet with three option rows morphs upward into a detail card:
   the option rows fade out, the detail content fades in, the close button
   stays anchored at a fixed offset, and the sheet height interpolates with a
   spring (response 0.36 s, damping 0.94). Cancel folds it back.

## Anatomy of an interaction

Every interaction in the panel must answer four questions before coding:

| Question | Meaning |
| --- | --- |
| **Trigger** | What input starts it (tap, key, gesture, load). |
| **Anchor** | What element keeps its identity and position across states. |
| **Settle** | How the final state is reached (timing, easing, reduced-motion fallback). |
| **Commit / cancel** | How it is confirmed, how it is abandoned, and what receives focus afterwards. |

## Rules that apply to every surface

### Trigger

- One gesture, one outcome. A tap either arms or commits, never both.
- Destructive actions require two distinct taps (arm, then commit). The first
  tap never performs the action.
- Keyboard users get the same path: `Enter`/`Space` arms and commits, `Esc`
  cancels. Never gesture-only.
- Touch targets are at least 44 x 44 px (already enforced for coarse pointers).
- A disabled control never arms; `aria-disabled` is set during in-flight work.

### Anchor

- Keep a single visual anchor across states (button, sheet, or container). Do
  not rebuild the element between states; mutate its content in place.
- Preserve identity and focus across the transition. Transfer focus only after
  the destination becomes interactive.
- The close affordance stays at a fixed offset while content morphs around it.
- Hit testing follows visibility: a transparent or dimmed layer must not
  intercept input. Use `pointer-events: none` / `aria-hidden` on hidden
  content.

### Settle

- Separate gesture tracking from the release animation. Track drag progress in
  state, animate the commit on release.
- Store committed state separately from in-flight progress; announce only the
  committed value.
- Use the design-token timings: 80 ms mask, 100-200 ms settle, 150 ms hover.
  Spring responses around 0.32-0.36 s with damping ~0.92-0.94.
- Respect `prefers-reduced-motion`: swap content without travel, drop blur,
  use opacity-only fades of ~120 ms. Never disable the action itself.
- Provide haptic feedback on commit where the platform supports it (not
  applicable in the browser; keep the visual settle instead).

### Focus and accessibility

- Keep focus inside the presented surface; restore it to the opener on
  dismissal.
- Label state changes via `aria-label` / `aria-pressed` / `aria-expanded`.
- Announce only committed values, not drag progress.
- Test partial dismissal while a keyboard is visible (mobile web).

### Resilience

- Test interrupted input, fast repetition, back navigation, long labels and a
  slow or failed response.
- Prevent duplicate submissions: set `busy` during the commit and disable the
  control.
- Cancel any pending animation task on unmount or dismissal.

## Applied surfaces

| Surface | Trigger | Anchor | Settle | Status |
| --- | --- | --- | --- | --- |
| Delete on detail page | Tap Delete, then Confirm; Esc, outside click or focus loss cancels | Delete button (label/colour swap in place) | Blur 80 ms, armed pill, submit on confirm; shares the page-wide armed state | Implemented (Snippets 022) |
| Danger row action (list and detail) | Tap arms, second tap commits; Esc, outside click or focus loss cancels | Button or link (label and colour swap in place) | 150 ms colour transition, armed pill; one danger control armed per page | Implemented (Snippets 022) |
| Bulk action bar (list) | Check one or more rows, then press a bulk action | The bar's count and the action buttons stay put while rows are selected | The bar appears with the selection column, the count updates in place, one POST form carries every checked key; native `confirm()` asks first; no JavaScript still submits | Implemented |
| Sidebar drawer | Menu button / Esc / scrim tap / Close button | Sidebar panel; focus moves in and back out | Slide 200 ms; page behind is inert; reduced motion: none | Implemented (focus model from Snippets 017) |
| Audit diff dialog | "View diff" button | Dialog; focus returns to the opener | Native `<dialog>` modal; backdrop click or Close dismisses | Implemented |
| List toolbar | Search / sort / filter / page size | Toolbar row; filters and chips expand beneath it | URL is the state; debounced search; invalid parameters render a banner | Implemented |
| Record form | Submit | Save button | Disabled with `aria-busy` while the POST navigates | Implemented |
| Filter chips | Add / remove | Chip | Fade | Existing |
| Theme toggle | Button | Icon | 150 ms colour; label and `aria-label` follow the theme | Existing |

## Verification checklist

- [x] `prefers-reduced-motion: reduce` disables travel and blur; actions still work.
- [x] Coarse pointers get 44 x 44 px targets.
- [x] Every gesture has a keyboard equivalent (`Esc` closes the drawer and cancels delete).
- [x] Focus returns to the opener after dismissal.
- [x] No transparent layer intercepts input (hidden regions are inert or `x-cloak`ed).
- [x] Long labels wrap in details and scroll in tables, never overflow the layout.
