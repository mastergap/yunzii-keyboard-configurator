# 0011. Fn layer overview

- **Status:** Accepted
- **Implementation:** Implemented
- **Date:** 2026-12-25
- **Supersedes / Superseded by:** —
- **UX reference:** [UX 0006](../ux/0006-fn-layer-overview/README.md) (Decided: Option A, tinted keys with a short caption)

## Context

The Fn layer section draws the same picture as Keys, so the user clicks every key to learn what
Fn + key does (ADR-0009). The Fn table already holds everything needed: each entry decodes to a
`KeyAction`, and `is_locked` separates what the app can change from built-in functions. A user
reported it, with about forty assigned keys on their keyboard.

## Decision drivers

- Show what the keyboard holds, never a guess: only entries the keymap read returned.
- Tell the kinds apart without colour alone (accessibility), in both themes.
- Keep the picture legible at the app's key sizes.
- The device layer stays free of UI types; captions belong to the app.

## Considered options

### Option A: Captions and kind styling on the keys (UX 0006 A)

**Pros:** nothing to click. **Cons:** short names must be defined for every function.

### Option B: Keyboard plus an index list (UX 0006 B)

**Pros:** least clutter. **Cons:** a list widget and selection sync.

### Option C: Filter chips (UX 0006 C)

**Pros:** answers "what did I change". **Cons:** names hidden until hover.

## Decision

Option A.

1. **Kinds.** On the Fn layer each key is one of: *yours* (entry the app can change: a named key
   or media function), *built-in* (a firmware function, or an entry the app has no name for: the
   same rule as `is_locked`), or *not assigned*. The Fn key and the knob are not classified. The
   kind comes from the keymap read; a failed or missing read shows no kinds.
2. **Styling.** Yours: a solid accent bar under the key. Built-in: a dashed outline and a muted
   fill. Not assigned: faded. The unsaved marker of UX 0004 stays on top. A legend above the
   keyboard names the four states.
3. **Captions.** An assigned key shows a short caption under its label, from a table in the app:
   the catalogue's names for keys and media functions, and a short name for each
   `FirmwareFunction`. An entry with no short name shows a generic caption ("Built-in"). Captions
   are truncated with an ellipsis, never wrapped. An unsaved edit shows the new function's caption.
4. **Inspector.** With no key selected, the Fn layer inspector says how many keys are yours,
   built-in and not assigned. A selected key also names its kind.
5. **Keys section.** Unchanged except for its unsaved marks. No tooltip in the first step: the
   full name is in the inspector.

## Consequences

- Positive: the whole Fn layer is readable at a glance; no new device traffic.
- Negative / trade-offs: captions are small and must stay short; two more drawing states on the
  keyboard canvas.
- Follow-up decisions needed: the filter chips and index list of UX 0006 B and C, if wanted.

## Security considerations

None identified: display only, from data already read. No new device commands, no network, no
new dependencies.

## Implementation plan

- [x] Short captions (`overview.rs`): a function from `KeyAction` to a short name for catalogue keys, media functions and every `FirmwareFunction`, tested against the captured Fn table (every non-empty entry has a caption of at most 8 characters)
- [x] Kinds (`overview.rs`, `fn_overview` in the shell): classify each key of a layer from the keymap and pending edits (yours, built-in, not assigned), with tests
- [x] The keyboard canvas draws the captions and the kind styling on the Fn layer, plus the legend
- [x] The inspector summary and the kind line of a selected key

## Changelog

- 2026-12-25 — Proposed, after UX 0006 was decided (Option A)
- 2026-12-25 — Accepted by the maintainer. Steps 1 to 3: captions, kinds, and the canvas drawing with the legend. Not yet seen in the window; the inspector summary is next
- 2026-12-25 — Step 4: with no key selected the Fn layer inspector counts the keys by kind; a selected key names its kind. Every checklist item is done; the window has not been looked at by the maintainer yet
