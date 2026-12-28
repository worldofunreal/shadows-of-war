# Shadows of War

Workspace rules: `../AGENTS.md`. This file holds only what is specific to this game.

## Release

- `./sow p` (production) and `./sow ptr` (`ptr.shadowsofwar.io`, same IONOS host) are the only deploy paths for web, backend and relay. `sow-dist/src/prod.rs` and `prod_relay.rs` own stage order and recovery; `site.rs` owns what differs between the two sites. `./sow help` lists the commands.
- Check for an active run before starting one. Never stop, duplicate or overlap it; both sites share the production lock.
- A run ships a snapshot of the working tree taken at start, uncommitted changes included. Later edits ship in the next run. Run it from the checkout that holds the code to ship.
- A deploy is done only when stage 8, public verification, passes.
- Live matches are never a reason to wait or to ask the owner. The pipeline handles them: relay-only runs keep matches playing, server and map releases leave each match with its own server generation, and database or ops releases close live lobbies first (owner policy).
- A match can only be verified by a server with its `simulation_rules_id`. Never remove an old server generation, or the drain, while a match still needs it for its rewards.
- Android (`./sow a`) is run only by the owner and needs committed, published source. `./sow p` does not authorize Play uploads.
- `sow-dist` and the test suites are deletion-only: a new check, stage or test needs the owner's approval first.

## Logs and backups

- Server generations: `530.sow-server-generations` cleans old ones on the IONOS host, not inside a jail, with a separate script and cron file per site. Failures must stay loud: leftover servers exhaust the host's memory.
- Logs: `sow-dist/deploy/freebsd/newsyslog/sow.conf` rotates each site's logs daily into `<log dir>/archive`. Nothing on IONOS deletes archives.
- Backups: the build VM (`ssh freebsd`, 192.168.122.34) pulls IONOS data and logs daily with `/usr/local/bin/sow-ionos-backup` into `zroot/backups/ionos/host`. Only its `--purge` deletes an IONOS archive, after matching its SHA-256. Mail has its own job, `sow-mail-backup`. Details are on the VM in `/zroot/backups/ionos/README`.
- Game data lives in IONOS `/var/db/{sow,sow-ptr,wou-id,valkey,epets}`, not in the jail datasets.

## Focus

- Work on the user's current goal. Drop secondary work that does not advance it.
- Repetitive execution, such as long checks or watching an authorized deploy, may go to one subagent. Diagnosis, design, the core fix and the final review stay with you.
- Do not present an expected retention effect as a measured one.

## Tutorial and campaign

- The game changes constantly. Do not add patterns, locks, blocking checks or tests that make steps harder to reorder or change.
- Before editing the flow, read the `sow-campaign-flow` skill (`/home/bizkit/Github/.agents/skills/sow-campaign-flow/SKILL.md`).
- Reuse the code path a behavior already has, for example the command a HUD button sends.
- New or changed text goes in all 15 languages, in the way locals would say it. Never translate literally.
- **Tutorial pinch hand:** DO NOT SWAP THE PINCH HAND. zoom_out = OPEN -> CLOSED (Pinch). zoom_in = CLOSED -> OPEN (Spread). Reported "backwards"? Compare the tutorial-hand-pinch-* images and tell the owner BEFORE touching anything. Whoever swaps this gets scolded like a prostitute in biblical times.

## Game invariants

- Conquest pace: read `docs/conquest-pace.md` before touching combat pace, and update it in the same change as any of its knobs.
- Match return order: server confirmation, rewards, each gained level, then guidance.
- Before map or thumbnail work, read `assets/maps/SOURCES.toml`, `assets/maps/_sources/thumbnail_frames.json` and the map generation code. Thumbnail work must not change playable map data.
- Nameplates, emotes and hero sheets: keep live communication separate from betrayal and archived recordings.
