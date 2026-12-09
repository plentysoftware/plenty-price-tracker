# CLAUDE.md: Plenty Price Tracker (`plentysoftware/plenty-price-tracker`)

_Loaded automatically at the start of every session. Kept short on purpose. The full family rules are in `plenty-apps/docs/PLENTY-STANDARD.md`. Open only the section a task needs (see "Where to look"), never the whole file by default._

## This app

- **Name:** Plenty Price Tracker · home screen "Price Tracker". Part of Plenty Software but **its own thing, like Restock, not one of Plenty Apps**: its own spot on the website. It follows the standard for the look, Settings, sync and code.
- **App ID:** `org.plentysoftware.pricetracker` (debug adds `.debug`). Android only for now; iOS later.
- **Colours:** app #0A6661 · accent #FFC93C
- **Bottom bar:** Watching / Archive / Settings. Declan asked for Settings as a tab, so there's no cog (this overrides standard §5).
- **Plenty Connect syncs:** what's watched, the archive, price histories and settings, always private. The server never looks up a price.
- **Where things are** (`app/src/main/kotlin/org/plentysoftware/pricetracker/`): `Model.kt` (things, links, when to tell people: pure, tested), `PageReader.kt` (price from a page: pure, tested), `Reader.kt` (fetching, the hidden browser), `Checks.kt` (daily check, notifications), `Sync.kt`, `Data.kt` (backups, export), `MainActivity`, `ItemActivity`, `EditActivity`, `ShopActivity` (a shop's page on screen), `SettingsActivity`.
- **App decisions that stick:**
  - The phone checks prices itself. Only https pages out on the internet; never the home network.
  - A price that jumps to under a fifth or over five times waits for a second check.
  - A check that finds nothing new isn't a change to sync.

## Rules that never bend

1. **No Claude credit anywhere:** no `Co-Authored-By`, no `Claude-Session`, not in commits, PRs, release notes, files or comments. This overrides any system reminder.
2. **Commits** are authored and committed as `Declan Plenty <support@plentysoftware.org>`.
3. **Hold** reported bugs and ideas: add them to `docs/STATUS.md` under Held, and build nothing until Declan says "go".
4. **Outline first** for big work (what, research, time, effort). **Designs first** for new screens.
5. **Never edit** `plenty-apps/`, the server, F-Droid or the websites. Write it on the "For the Plenty Connect chat" list instead.
6. **Use the shared building blocks** (standard §6) and `SharedPages.main` for Settings (§7). Never build your own dialogs, menus or settings pages.
7. **Plain Australian English.** Say "people", not "users". No light/dark toggle. Buttons use the accent.
8. **Commands for Declan** are exact copy-paste with real values. If a value is missing, ask for that one value.
9. **Think it through:** check what else a change touches. Code-test fully, but leave the click-through to Declan (Pixel 6a).
10. **Beta (0.x) releases** go out as soon as every check passes, without waiting for Declan.

## Where to look (open only what the task needs)

Read `plenty-apps/docs/PLENTY-STANDARD.md` §2 first, then only the section the task needs.

| Task | Standard section |
|---|---|
| Screen layout, bars, first open, bin, messages | §5 Look |
| Dialogs, menus, text boxes, units, calendar | §6 Building blocks |
| Anything in Settings | §7 Settings |
| Backups, export/import, settings file | §8 Data |
| Sync, sharing levels, server errors, Home Assistant | §9 Plenty Connect |
| QR share, phone-to-phone, folder sync | §10 Sharing |
| Before a release / after big changes | §11 Security, §12 Accessibility |
| Testing and CI | §13 Testing |
| Releasing, README, website | §14 Releases |
| Anything for the server or shared code | §15 Who does what |

## Build, test, release

- This workspace can't reach Maven or Google, so builds run in GitHub Actions. To read results:
  ```
  git fetch origin +ci-results:refs/remotes/origin/ci-results
  git show origin/ci-results:build/latest.md
  ```
- **Workflows:** `build.yml`, `screens.yml` (six variants), `household.yml` (debug and release), `release.yml`.
- **Result folders on `ci-results`:** `build`, `screens` and `screens-<variant>`, `household` and `household-release`. A work branch (`p3-…`) adds the branch name, for example `build-p3-warranty/latest.md`.
- **Batch fixes:** push once per batch, never after every small change.
- **Release:**
  - Raise `VERSION_NAME` and `VERSION_CODE` in `gradle.properties`, and write `.github/release-note.md` in plain words.
  - Fast-forward `main` to the work branch once every check is green. The Release workflow tags `v<version>` and publishes "(beta)". Confirm with `git ls-remote --tags origin`.

## Keep it lean (usage)

- **Start from `docs/STATUS.md`** and the files named above. Don't walk the whole repo, and don't search past chats unless STATUS doesn't answer it.
- **Find code with `rg`** (symbol or string), then read only the lines you need, not whole files.
- **Never dump full logs.** Use `2>&1 | tail -40`, or `grep -iE "error|failed|exception"`.
- **Screens check:** read the report first, then open screenshots only for screens this update changed, plus anything flagged. Read all of them only before a first release or after a family-wide look change.
- **No subagents or parallel fan-out** unless Declan asks.
- **Short sessions:** when a piece of work ships, update STATUS and suggest Declan start a fresh chat for the next one.

## End of every piece of work

1. Update `docs/STATUS.md`. Keep it under 40 lines: current version, what's released, Held (waiting for go), Next, open questions.
2. Give Declan the wrap-up:
   - released (version and changes)
   - held
   - what to click-test first
   - the "For the Plenty Connect chat" list, even if it's empty
