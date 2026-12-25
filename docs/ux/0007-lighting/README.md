# UX 0007: Lighting

- **Status:** Decided (2026-12-25)
- **Date:** 2026-12-25
- **For:** the Lighting section of the shell ([UX 0001](../0001-app-shell/README.md)); the write model of [UX 0003](../0003-apply-verification-and-restore/README.md); [ADR-0008](../../adr/0008-writing-to-the-keyboard.md) (the `0x07` lighting write, not implemented yet)

## The problem

The Lighting section is a placeholder. The keyboard's on-board lighting is one state: effect,
speed, brightness, direction and colour, read with `0x87` and written with `0x07`
([write-commands.md](../../research/protocol/write-commands.md)). The view has to be honest about what the app can do today:

| Control | What is known | In the mockups |
| --- | --- | --- |
| Effect | The vendor lists 21; only **Wave** (`04`) and **Color Spring** (`0B`) have been captured | the other effects are shown as "soon" and disabled |
| Brightness | 0 to 4 | works |
| Speed | 0 to 4, **stored inverted** (`4 - UI speed`) | works; the app converts |
| Direction | Outward / Inward, seen with Color Spring | works |
| Colour | A custom RGB colour; the rainbow ("Shining") encoding is not captured | swatches plus hex and R/G/B fields (no native picker in iced); Rainbow is "soon" |
| Other bits | Byte 4's low nibble is not understood | kept exactly as read (read-modify-write); the app never writes back anything it did not read |

Out of scope: per-key RGB, Music Follow, Light Shadow. The preview strip is an approximation, not
what the keyboard shows. The key question is the **write model**: lighting is cosmetic and instantly visible,
but a wrong write still changes the keyboard's saved state (a restore must keep the original bytes).

Mock data: Color Spring, brightness 4, speed 0, outward, colour RGB(176, 86, 3). Light and dark
theme, keyboard focus and WCAG AA contrast are covered.

## Options

Open `option-a.html`, `option-b.html` and `option-c.html` in a browser (offline).

### Option A: unsaved until Apply all

Changes stay unsaved and show in the same banner as key edits ("N unsaved changes in Lighting");
**Apply all** writes them with a restore point first, then the banner reports the result and offers
**Restore** (UX 0003). One mental model for everything.

### Option B: live, with Undo

Each change is written when you let go of a control, read back and checked; a status line says
"Written and checked" with an **Undo** button that writes the previous state back. No banner.

### Option C: a page-level Apply

The Lighting page has its own **Apply lighting** and **Revert** buttons next to its title. Key
edits and lighting are applied separately; the global banner is not used for lighting.

## Comparison

| | A: banner (Apply all) | B: live with Undo | C: page Apply |
| --- | --- | --- | --- |
| Consistent with key edits (UX 0003) | yes | no | partly |
| Sees the result on the keyboard quickly | after Apply all | immediately | after Apply lighting |
| Writes to the keyboard per click | no | yes: many writes while exploring | no |
| Risk of a bad write while exploring | none until Apply | each step is a real write | none until Apply |
| Restore point | one, for everything applied | one per change (many files) or a session point | one per apply |
| Effort | smallest (reuses the banner and Restore) | largest (debounce, queue, per-change verify) | medium (another apply flow) |
| Fits iced | banner is built | needs a write queue | a second set of buttons |

## Open questions

- B writes the keyboard's saved state on every change; is that acceptable while exploring effects?
- With A or C, should lighting wait in the same restore point as key edits when both are applied?
- Should the rainbow colour wait for its own capture (as drawn), or be hidden until then?

## Decision

**Option A** ([option-a.html](option-a.html)), chosen by the maintainer on 2026-12-25.

- **Why:** lighting changes behave like key edits: unsaved until **Apply all**, one restore point,
  one Restore. It reuses the banner of UX 0003 and avoids a stream of writes while exploring.
- **Tweaks:** none to the mockup. The ADR makes the honesty rules strict: a control is editable
  only where its encoding was captured (see ADR-0012).
- **Open questions, answered by defaults** (change them in the ADR if wrong): lighting and key
  edits share one restore point when applied together; Rainbow stays visible as "soon".
- **Not chosen:** B (live with Undo) writes the keyboard's saved state on every click and is the
  most work; C (page-level Apply) adds a second apply flow.
- **ADR:** [0012](../../adr/0012-lighting-view-and-write.md) (Proposed).
