# UX proposals

Any change that adds or reshapes UI starts here, **before** its ADR is written or adjusted and
before any code. Process: [../process/workflow.md](../process/workflow.md).

## Process

1. `/ux-proposal <topic>` creates `NNNN-<topic>/` with 2–3 alternative HTML mockups and a
   `README.md` comparing them. Status: `Open`.
2. The maintainer opens the files in a browser, compares, and picks an option (or asks for a mix).
3. `/ux-decide NNNN <choice>` records the decision (status `Decided`) and creates or adjusts the
   ADR that implements it.
4. The ADR is reviewed and accepted, then implemented with `/implement-adr`.

Statuses: `Open` (options under review), `Decided` (option chosen, ADR linked), `Superseded by NNNN`.

## Rules for mockups

- One self-contained `.html` file per option: inline CSS/JS, **no CDNs, web fonts, external images
  or network requests**. It opens offline by double-click.
- Mock data only; mockups never talk to a real device.
- Realistic for the native toolkit chosen in ADR-0002 (iced): no browser-only effects.
- Light and dark themes, keyboard navigation with visible focus, WCAG AA contrast.
- Original, modern design. Never copy the vendor app's look, icons or assets.

## Index

| #  | Topic | Status | Decision | ADR |
| -- | ----- | ------ | -------- | --- |
| 0001 | [App shell and navigation](0001-app-shell/README.md) | Decided | [final.html](0001-app-shell/final.html): sidebar + inspector, amber accent, unsaved-changes banner | [0006](../adr/0006-app-shell-and-navigation.md) |
| 0002 | [Linux device access](0002-linux-device-access/README.md) | Decided | [option-c.html](0002-linux-device-access/option-c.html): banner under the top bar | [0007](../adr/0007-linux-device-access-setup.md) |
| 0003 | [Apply verification and restore](0003-apply-verification-and-restore/README.md) | Decided | [option-a.html](0003-apply-verification-and-restore/option-a.html): the unsaved-changes banner reports and offers Restore | [0008](../adr/0008-writing-to-the-keyboard.md) |
| 0004 | [Key assignment](0004-key-assignment/README.md) | Decided | [option-a.html](0004-key-assignment/option-a.html): inspector tabs with a searchable picker | [0009](../adr/0009-key-assignment-view-and-edit-model.md) |
| 0005 | [Profile switching](0005-profile-switching/README.md) | Decided | [option-a.html](0005-profile-switching/option-a.html): a three-way profile switch in the top bar | [0010](../adr/0010-profile-switching-in-the-app.md) |
| 0006 | [Fn layer overview](0006-fn-layer-overview/README.md) | Decided | [option-a.html](0006-fn-layer-overview/option-a.html): tinted keys with a short caption and a legend | [0011](../adr/0011-fn-layer-overview.md) |
| 0007 | [Lighting](0007-lighting/README.md) | Decided | [option-a.html](0007-lighting/option-a.html): lighting changes stay unsaved until Apply all | [0012](../adr/0012-lighting-view-and-write.md) |
| —  | (next candidates: macro editor)
