# 0010. Profile switching in the app

- **Status:** Accepted
- **Implementation:** Implemented
- **Date:** 2026-12-25
- **Supersedes / Superseded by:** —
- **UX reference:** [UX 0005](../ux/0005-profile-switching/README.md) (Decided: Option A, a profile switch in the top bar)

## Context

The keyboard has three profiles and one is in use. The device layer can read the active profile
and switch it with a read-back check (`read_active_profile`, `switch_profile`; ADR-0005, ADR-0008),
but the app does not use it: it reads and shows Profile 1 whatever the keyboard is using, and every
key edit targets Profile 1. A user on Profile 2 sees, and would change, the wrong keymap.

## Decision drivers

- Show what the keyboard really holds: the keys of the profile in use.
- A switch is written to the keyboard at once (ADR-0008, rule 3: verify after write). It is not an
  unsaved change and not part of Apply all.
- Unsaved key edits belong to one profile each and must not be lost or applied by a switch.
- Device input is untrusted; the app never blocks its UI on the keyboard.

## Considered options

### Option A: Switch in the top bar; the keys follow the active profile

UX 0005 Option A. **Pros:** one click, always visible, simplest state. **Cons:** one click writes
to the keyboard.

### Option B: Show a profile separately from making it active

UX 0005 Option B. **Pros:** looking never writes. **Cons:** two states, and a rule for editing a
profile that is not in use.

### Option C: A Profiles section with a confirmation

UX 0005 Option C. **Pros:** confirmation. **Cons:** three clicks for a reversible action.

## Decision

Option A.

1. **The active profile is read with the keymap.** On connect and on Rescan the app reads the
   active profile first, then the base table of that profile and the Fn table. A failed read leaves
   the profile unknown and the keys read-only with the reason; it never assumes Profile 1.
2. **Edits carry their profile.** A key edit targets the profile that was shown when it was made.
   Pending edits are kept per profile; the banner lists the counts and says that switching does not
   apply or discard them. Apply all writes each edit to its own profile (ADR-0008).
3. **The switch.** A three-way switch in the top bar (UX 0005). Pressing a profile runs
   `switch_profile` in the background. While it runs, the switch and the key edits are disabled and
   a banner says "Switching the keyboard to Profile N…" (the keyboard picture is not dimmed; edits and Rescan are ignored until it ends). Results:
   - `Verified` or `Unchanged`: the keymap of that profile is read and shown, and a short
     confirmation is displayed;
   - `DidNotTake`: the app keeps showing the profile the keyboard reports and says so, with Try
     again; nothing else was changed;
   - an error (keyboard gone, permission): the message from the device layer, and the app reads
     the state again when the keyboard is back.
4. **The Fn layer.** Fn can only be read and verified for Profile 1 (ADR-0008). When another
   profile is active, the Fn layer section says so and is read-only.
5. **No polling.** Switching with the keyboard's own keys is noticed on Rescan or after the next
   switch, not by polling.
6. **Profile 3.** Its read-back has not been observed on hardware. A hardware test for
   `switch_profile` over all three profiles, run with the maintainer's consent and the profile
   restored afterwards, comes before the switch is offered for Profile 3.

## Consequences

- Positive: the Keys view and every edit match the keyboard; profile mistakes become visible.
- Negative / trade-offs: one more background job and one more read at connect; edits for a profile
  that is not in use stay pending until Apply all.
- Follow-up decisions needed: per-profile lighting and settings (separate topics).

## Security considerations

- The only new bytes sent are the `0x05` profile switch built by `build_profile_switch`, with a
  profile bounded to `0..3`. No firmware-update, bootloader or reset command.
- The reply to `0x85` is validated (command byte and profile range) before use.
- Nothing is sent when the profile is already active or the first read fails.
- No network, no new dependencies, no `unsafe`.

## Implementation plan

- [x] Read the active profile on connect and Rescan; read that profile's base table; Keys and edits follow it (`read_keymap` reads `0x85` first; edits target that profile; the top bar shows it; marks show only the shown profile's edits)
- [x] Per-profile pending edits and the banner wording (switching neither applies nor discards): edits carry their profile, a profile button shows its unsaved count, and the switch confirmation says unsaved changes are kept
- [x] The top-bar switch, the background switch job and its states (switching, verified, did not switch, error). Not yet run against the real keyboard
- [x] ~~Apply all writes the edits of profiles that are not in use~~ Dropped: a `0x13` write always goes to the active profile's table whatever its profile byte says (two hardware runs, 2026-12-25), so Apply all writes only the edits of the profile in use and says the others wait for that profile
- [x] Refuse a write whose target profile is not the active one, in the device layer (`apply_key`, `apply_changes` and `restore_changes` read `0x85` first and refuse with `NotActiveProfile`, sending nothing else), so a caller cannot write to the wrong profile by passing another index
- [x] The Fn layer section for a profile other than Profile 1 (read-only notice) (staging is refused and the inspector says "The Fn layer can only be changed on Profile 1 for now." for a selected key)
- [x] An opt-in hardware test of `switch_profile` over the three profiles, restoring the original profile (needs the maintainer's consent each run). Run once on 2026-12-25 with consent: Profile 1 to 2 to 3 and back, each switch verified by the read-back

## Changelog

- 2026-12-25 — Proposed, after UX 0005 was decided (Option A)
- 2026-12-25 — Accepted by the maintainer. Step 1: the app reads the active profile with the keymap, Keys and edits follow it, the Fn layer is read-only unless Profile 1 is active. Not yet run against the real keyboard
- 2026-12-25 — Step 3: the top-bar switch with its background job and banner states. Apply all writes only the edits of the profile in use for now (new unticked item). Not yet run against the real keyboard
- 2026-12-25 — Hardware test of `switch_profile` (opt-in, `YUNZII_ALLOW_PROFILE_SWITCH=1`) run with the maintainer's consent: Profiles 2 and 3 verified by the `0x85` read-back, original profile restored. The profile read-back for Profile 3 is `85 02`
- 2026-12-25 — Tried to write to a profile that is not in use on hardware (maintainer's consent): the write with profile byte 1 landed in the active profile's table; restored and verified. Code for writing other profiles dropped; Apply all stays limited to the profile in use
- 2026-12-25 — Second hardware run (Profile 2 active, profile byte 0): the write landed in table 1. Conclusion: a `0x13` write always goes to the active profile's table. Writing other profiles' edits dropped; a device-layer guard added as a new item. A possible later flow (switch to the profile, write, switch back) would need its own decision
- 2026-12-25 — Device-layer guard: `apply_key`, `apply_changes` and `restore_changes` read the active profile first and refuse a target on another profile. Every checklist item is done. The app's whole flow (switch, pick a key, Apply, Restore) has not been run on the real keyboard
- 2026-12-25 — The app's write path ran on the keyboard on the active profile (see ADR-0009 changelog). The top-bar switch itself was exercised only through `switch_profile` (hardware test), not through the window
