---
name: ux-proposal
description: Create 2–3 alternative UI/UX proposals as self-contained offline HTML mockups for a screen or flow, plus a comparison README. Use before any ADR or code that adds or reshapes UI.
argument-hint: "<screen or flow, e.g. key remap view>"
---

# Create UX proposals

Topic: $ARGUMENTS

1. Read `docs/ux/README.md` (rules + index), `docs/research/web-configurator-features.md`
   (functionality to cover) and any decided proposals the new one must stay consistent with
   (shared app shell, colours, typography).
2. Next number = highest in `docs/ux/` + 1 (4 digits). Create `docs/ux/NNNN-<kebab-topic>/`.
3. Write `option-a.html`, `option-b.html` (and optionally `option-c.html`). Each one:
   - is a **single self-contained file**: inline CSS/JS, no CDNs, no web fonts, no external
     images, no network requests; opens offline by double-click;
   - shows the full feature set for the topic with realistic mock data (B75 Pro 75% layout + knob);
   - is clearly different from the other options (layout, interaction model), not a recolour;
   - is **implementable in the chosen native toolkit** (see ADR-0002: iced widgets + canvas):
     avoid effects that rely on browser-only features;
   - covers light and dark themes, keyboard navigation and visible focus, and readable contrast
     (WCAG AA);
   - is a modern, original design: never copy the vendor app's look or assets.
4. Write `README.md` in the folder: `Status: Open`, the problem, a short description of each
   option, a pros/cons table, open questions, and a `Decision` section left empty.
5. Add a row to the index in `docs/ux/README.md`.
6. Tell the user how to open the files and ask them to choose (or mix) options. Do not write
   ADRs or code for this UI until the user decides; then use `/ux-decide`.
