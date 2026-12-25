# 0008. Writing configuration to the keyboard

- **Status:** Accepted
- **Implementation:** In progress
- **Date:** 2026-12-25
- **Supersedes / Superseded by:** —
- **UX reference:** [UX 0003](../ux/0003-apply-verification-and-restore/README.md) (Decided: Option A, the
  unsaved-changes banner from [UX 0001](../ux/0001-app-shell/README.md) reports the result and offers Restore)

## Context

Reading is done (ADR-0005): enumeration, the transport, the keymap tables and their firmware
functions. The configurator's purpose is writing, and nothing in `crates/device` sends a write.
Writes were only **observed** in the vendor app, with the maintainer's consent
([write-commands.md](../research/protocol/write-commands.md)):

| Command | What | Checksum |
| ------- | ---- | -------- |
| `0x05` | Set the active profile | byte 7, over bytes 0 to 6 |
| `0x07` | Lighting state (effect, speed, brightness, colour) | byte 8, over bytes 0 to 7 |
| `0x13` | One base-layer entry | byte 7, over bytes 0 to 6 (the entry is not covered) |
| `0x15` | One Fn-layer entry | same as `0x13` |

Facts that make writing risky:

- The keyboard sends **no acknowledgement** the vendor app reads, so a write that failed looks
  like one that worked. The only proof is reading back.
- The vendor app **does not write back what it read** for lighting (byte 4's low nibble and the
  custom colour change), and cannot reproduce every Fn entry byte for byte. A naive
  read-modify-write loses data.
- The vendor app has a factory-reset link without confirmation; one accidental click already wiped
  the maintainer's settings and changed table 0. Reset, firmware and bootloader traffic stay out
  of scope (ADR-0004, rule 2).
- Not captured yet: macros, three-key combinations, key disabling, per-key lighting, the knob
  function, the other settings, and whether the `0x85`/`0x86` bracket is needed around writes.

## Decision drivers

- Never damage the user's configuration: write only what they changed, and be able to undo it.
- Failure must be visible: no silent partial writes.
- A small, auditable set of commands, not a general "send bytes" capability.
- Testable without a keyboard (byte fixtures); hardware tests are opt-in.
- Fits the existing staged-edit model (pending edits and "Apply", ADR-0006).

## Considered options

### Option A: Write immediately on every edit (the vendor app's way)

Each change is sent as soon as it is made. **Pros:** simple, matches the vendor app. **Cons:** no
chance to review, a half-finished edit session leaves the keyboard half-changed, conflicts with the
pending-edits banner and "Apply all" already designed in ADR-0006.

### Option B: Staged edits, applied as a minimal diff with snapshot and verification

Edits stay pending in the app. Apply (1) reads the current state, (2) saves a local snapshot,
(3) sends one write per changed entry, (4) reads back and compares, (5) reports exactly which
entries did not verify. **Pros:** reviewable, reversible, honest about failure, writes the least
possible. **Cons:** more code than A; a snapshot file to manage.

### Option C: Rewrite whole tables

Read a table, change it in memory, write every entry. **Pros:** simple mental model. **Cons:** 96
writes per layer for one change, rewrites bytes we do not understand, much longer exposure to a
mid-write failure. Rejected.

## Decision

Option B, with these rules:

1. **Allow-list of commands.** `crates/device` gets a typed write API with exactly the commands
   above (`0x05`, `0x07`, `0x13`, `0x15`), each with its own encoder and its own checksum rule.
   There is no function that sends arbitrary bytes. A new command needs its capture documented and
   this ADR (or a successor) amended.
2. **Never encode a reset.** The encoder refuses the entry `0A 02 00 00` (the "Reset" function) and
   any command not on the list, and the UI does not offer it. Firmware, bootloader and
   factory-reset commands remain out of scope.
3. **Read, snapshot, write, read back.** Before the first write of an Apply the app reads the
   affected tables and saves a snapshot (raw bytes, schema-versioned, written atomically to the
   app's data directory, parsed with size limits and validation on load, ADR-0004 rule 4). After the
   writes it reads the same entries back. Each entry is reported as verified or not.
4. **Minimal diff, preserving what we do not understand.** One `0x13`/`0x15` write per changed
   entry. Lighting is read with `0x87`, changed in the decoded fields only, and written with all
   other bytes kept as read. Unknown entry shapes are never rewritten.
5. **Failure is visible.** A write error or a mismatch stops the Apply, keeps the remaining edits
   pending, and offers "restore from snapshot", which uses the same writes. The user is never told
   it worked when it did not.
6. **Needs a connected, openable keyboard.** No connection, no write (already the behaviour of
   Apply in the shell).
7. **Hardware write tests are opt-in.** They are `#[ignore]`d and additionally need an environment
   variable, run only with the maintainer present, use a key that is at its default so the undo is
   exact, and restore it. CI never writes.
8. **First wiring is one feature at a time**, each with captures and fixtures (ADR-0005's "one PR
   per feature"): base-layer key, Fn-layer key, profile switch, lighting. Macros, combos of three
   keys, per-key lighting and settings need captures and are not covered until then.

## Consequences

- Positive: safe by construction; the user can always return to the pre-Apply state; the
  vendor app's lossy round trip is not repeated.
- Negative / trade-offs: slower and larger than writing straight through; snapshots need a place
  to live and a format to keep stable.
- Follow-up decisions needed: where the snapshots live and for how long; a UX proposal for the
  verification-failed and restore states; whether writes need the `0x85`/`0x86` bracket (settled by
  the first supervised hardware test); whether base table `N` really is Profile `N + 1` for tables 1
  and 2.

## Security considerations

- **Device I/O:** writes are the most dangerous thing this app does. The allow-list in rule 1 and
  the refusal in rule 2 keep the app unable to send reset, firmware or bootloader traffic even if
  the UI is buggy. No raw-bytes API exists to misuse.
- **Untrusted data:** read-back replies are validated like every report (ADR-0004 rule 1) before
  they are compared or stored.
- **Files:** snapshots are local, never uploaded, parsed defensively with a size limit and a schema
  version; a corrupt snapshot is refused, not partly applied. No secrets or host paths are stored in
  them.
- **Blast radius:** a bug in the diff logic could write the wrong entry; the snapshot and the
  read-back bound the damage and make it visible.
- **No network, no `unsafe`.**

## Implementation plan

- [x] Write encoders for `0x13` and `0x15` in `crates/device`, byte-exact against the captured frames, with the reset refusal (`write.rs`: `build_key_write` builds frames only; the profile is bounded to `0..3` structurally, the mapping of profiles 2 and 3 is still unconfirmed)
- [x] Snapshot: read the affected tables, save and load them (versioned text format with strict parsing and a 16 KiB limit in `snapshot.rs`; `store.rs` saves atomically, owner-only on Unix, in the user's data directory, keeps the newest 10, refuses symlinks on load)
- [x] Apply a changed base-layer key: read, snapshot, write, read back, per-entry result; supervised hardware test (`apply_changes` in `batch.rs`; hardware test run on 2026-12-25 at base-layer position (1, 4), which has no physical key: A assigned, verified, restored, whole table identical)
- [x] Same for the Fn layer (hardware test run on 2026-12-25: Fn + Q set to Brightness Up, verified, restored, whole table identical; the first run showed that a write takes effect after a short delay, so the read-back polls)
- [x] `0x05` profile switch (encoder, read-back through the active-profile read). Encoder done (`build_profile_switch`, byte-exact against the three captured frames); the active profile reads back in byte 1 of the `0x85` reply (captured 2026-12-25), and `switch_profile` does the checked send: it reads first, sends nothing if the profile is already active, and polls the `0x85` reply until it shows the wanted profile (mock-tested; the app does not call it yet and it has not been run on the keyboard as one call)
- [ ] `0x07` lighting with read-modify-write that keeps unknown bytes
- [x] UX proposal and decision for the verification-failed and restore states (UX 0003, Option A)
- [x] Wire Apply into the app: the banner states of UX 0003 (writing, verified, did not take, connection lost, keyboard changed, restored), with Restore (key edits only, through ADR-0009; not yet run on a real keyboard)
- [ ] Capture and document what is still missing (key disabling, three-key combos, macros, per-key lighting, settings) before covering them

## Changelog

- 2026-12-25 — Proposed
- 2026-12-25 — Accepted by the maintainer (confirmed in session; status recorded here)
- 2026-12-25 — Key-write frame encoders added (frames only, nothing is sent), reset refused
- 2026-12-25 — Snapshots: format, capture through read commands only, and an on-disk store (newest 10 kept). Nothing is wired into the app yet
- 2026-12-25 — `apply_key`: read, check against the snapshot, write one key, read the whole table back and compare; nothing is sent when anything before the write is wrong. An opt-in hardware test (Fn + Q) exists but has not been run. Not wired into the app
- 2026-12-25 — First hardware write (Fn + Q, then restored). The keyboard applies a write after about 140 ms, so `apply_key` polls the read-back; the first run read back too early, reported a false mismatch and did not restore the key (put back by hand afterwards)
- 2026-12-25 — UX 0003 Decided (Option A); UX reference and plan updated. The decision itself is unchanged, so the ADR stays Accepted
- 2026-12-25 — Apply wired into the app for key edits (ADR-0009): `apply_changes` and `restore_changes` in `crates/device`, restore point saved first, UX 0003 banner states. Not yet run on a real keyboard
- 2026-12-25 — First base-layer write on hardware, with the maintainer's go-ahead: position (1, 4) (no physical key) set to A, verified, restored, table identical. Opt-in test `changes_and_restores_an_unused_base_layer_position_on_the_keyboard`
- 2026-12-25 — `build_profile_switch` builds the `0x05` frame (frame only, not sent anywhere). Reading the active profile back still needs a capture
- 2026-12-25 — The active profile is byte 1 of the `0x85` reply (switched Profile 1 to 2 and back on hardware with the maintainer's consent; capture added). Profile 3 not read back yet
- 2026-12-25 — `switch_profile` and `read_active_profile` in `crates/device`: read, send only when needed, poll the `0x85` reply to verify. Device layer only; no UI yet
- 2026-12-25 — `switch_profile` run on hardware over all three profiles (maintainer's consent): each switch verified by the `0x85` read-back, profile restored. Profile 3 reads back as byte 1 = `02`
- 2026-12-25 — The profile byte of `0x13` does not select the table: with Profile 1 active, a write with profile byte 1 changed table 0 (maintainer's consent; restored, verified). Only write with the active profile's index. The mapping of profiles 2 and 3 for writes is still unknown
- 2026-12-25 — Second run with Profile 2 active: a `0x13` write with profile byte 0 changed table 1. So a write always goes to the active profile's table; the profile byte does not choose it (maintainer's consent; restored, verified, back on Profile 1)
- 2026-12-25 — Because a write always goes to the active profile, `apply_key`, `apply_changes` and `restore_changes` now read `0x85` first and refuse a target on another profile (ADR-0010)
