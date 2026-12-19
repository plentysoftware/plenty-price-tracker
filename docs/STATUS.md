# Plenty Price Tracker: status

## 0.22.0 released (19 Dec 2026)

- **Released:** https://github.com/plentysoftware/plenty-price-tracker/releases/tag/v0.22.0 (pre-release, beta), from `main` 1ba63ac, Release run 50441482701.
- **Signing:** all three APKs (arm64, armv7, x86_64) checked with `apksigner verify --print-certs`: SHA-256 `1a5e1a45d5a311f2806e65d273ced968aea737f7d70c9c5c8eb4bfe62a45d83b`, the family key.
- **F-Droid:** in the Plenty Apps repo (`plenty-fdroid`); repo.yml 50442719331 green; https://apps.plentysoftware.org/repo/index-v1.json lists 0.22.0.
- **Website:** plentysoftware.org deploy.yml 50444313068 green; plentysoftware.org/apps/price-tracker/ shows 0.22.0, and Price Tracker is in the apps page's Everything else group.
- **Old releases:** 0.1.0 deleted; 0.21.0 kept as the fallback. Tags kept.

## 0.22.0 ready (18 Dec 2026, the alignment round): on Plenty Core 0.32.0, not released (the main session releases)
- **On Plenty Core 0.33.0 (19 Dec):** submodule at v0.33.0 (b75dbcd). Join through Core's one flow (its own dialog, first open's Use Plenty Connect? and its welcome back are gone; plentyconnect://join links open it with the link in its box); Help and Send feedback pages; the privacy round; ChoiceDialog; Settings, the third tab, has no Back on its first page (`SettingsPage { tab }`), and tapping it again starts Settings at its top; a thing beside Watching's list on wide screens. Household now walks again after a reinstall with a new code (first walk's problems kept): **green at be401f8 (50375617311)**. One debug key. Sideways: the app card is left off the Settings tab on a short screen, so Plenty Connect shows whole. Runs: **all green at 2e757fa** (Build 50423716461, Screens 50423716479, Household 50423716453). Ready to release; the push to `main` is Declan's call (the permission check refused it, 19 Dec).
- **Paused (18 Dec, heat):** 478ef8b: Build 50245871427 green; Household 50245871377 red (the Core walker item above, fixed in Core's `core-0320` for v0.32.0); Screens 50245871321 was queued. Next: when v0.32.0 is out, point the submodule at it and run again.
- **Version** 0.22.0, VERSION_CODE 11 (APKs 111, 112, 113, above 0.21.0's). Submodule at Core `origin/main` 43bf3ad
  (0.32.0's content; from 0.31.2). Release note `.github/release-note.md` for Declan's users.
- **Core 0.32.0 moves:** `Tapped::Move(m) => action(…, m.id())` (the six were already answered, the model for every
  app); `open_phone` and `open_folder` gone (Core opens those pages; the folder page still comes from
  `othersync::page`); Slint from `tools/slint.sh` in Build, Release, Screens and Household; licence GPL-3.0-only
  (already); AppInfo already sends `group` and `install`; Screens and Household given 150 min.
  `sync_restoring` isn't used: Price Tracker's round isn't Plenty Core's engine, and its records are named by the
  person (`<person>.t-…`, 0.1.0's TrackerSync), so a reinstall or a new phone takes them straight away.
- **Alignment findings fixed:** Sync with another device and Sync through a folder honour **What this app sends**
  (things, settings), both ways, as Plenty Connect does (decision 6 is replaced; test
  `devices::tests::what_this_app_sends_is_honoured_between_devices`); the old words are the family's ("Bring back a
  backup", "The newest 7 are kept", in `words/changed.json`).
- **Phone findings fixed** (click-through 1.2.0 §7): Watching's line says when notifications are off, so alerts can't
  arrive (finding 3).
- **Left, and why:**
  - Join Plenty Connect's QR scan and "use the Plenty Connect on this phone": Core 0.33.0's Join flow, per the brief.
  - **Household red at 478ef8b (run 50245871377), a Core walker item** (passed to the Core helper; the check is not
    weakened): Settings is Price Tracker's third bottom tab, so Core 0.32.0's `tools/screens.py` walks the Watching and
    Archive tab buttons under Settings as if they were Settings rows (report: "Settings › Watching › Add something to
    watch…", then "Settings › Archive"), and its last Back leaves the app: "the walk didn't come back to Settings (it
    ended on another app)". Suggested fix in Core: the Settings walk skips the bottom bar's tabs (`tabs()` already
    finds them, and `walk_tabs` pictures them). Re-run once Core has it.
  - The Household check's reinstall and leave-and-join-again steps (Core 0.32.0's note): they join through the walk's
    join link and Join button, which Core 0.33.0's Join flow replaces; written then.
  - An Update test from 0.1.0 (part 3 §0.3): the takeover is unit-tested (`takeover.rs`); a CI test installing 0.1.0
    with data and updating in place is still to write (Calculator's is the model).
  - The Settings tab's title bar shows Back on its root (finding 5): Plenty Core's `SettingsPage` always has Back; a
    Core item for apps with Settings as a tab.
  - Two Add buttons, the Add form moving with the keyboard, the missing-price fix being two taps deep, the Edit page's
    fields, "checked today" with no per-shop summary (findings 1, 2, 4, 6, 8): the rewrite kept 0.1.0's screens; left
    for Declan's own look on the phone after this round.

### Feature parity (0.22.0)
The table "Parity with 0.1.0" below still holds (every row Built, iOS held at Declan's word, the Kotlin backup choices
replaced by the family's); 0.22.0 adds What this app sends honoured by every way of syncing.

## Alignment round (18 Dec, on `rust`, goes out with 0.22.0)

- Watching at large text: a thing's card is as tall as its words need (its fixed 72 px let the name and lines run over the next card). 404906f: Build 50075070555, Screens 50075070830 green; Household 50075070900 green on its re-run (the first try came up black after first open, an emulator start problem: adb couldn't reach its daemon).
- Still open from the findings: Other ways to sync sends everything whatever "What this app sends" says (decision 6; a bigger change, for 0.22.0's own work).

## Version
- **On Plenty Core 0.31.1 (17 Dec):** the `plenty-core` submodule is at the released `v0.31.1` (488bed2; a text box opens the keyboard only on a tap), not this app's own Core branch; 0.30.0's changes are in (Help's Plenty Software row answered with `Tapped::Open`, privacy and export at their defaults, Slint's private keyboard patch after the download); the Screens check uses the submodule's own `tools/screens.py` (it carries on after a form's Save) instead of the `screens-tool` branch's. Gradle gets 4 GB on GitHub on the command line (with `-p android` it never read the repo's `gradle.properties`, so packaging ran on the 512 MB default and sometimes ran out). Price Tracker keeps its own bin in its own file (not Plenty Core's store), so `binfile` doesn't fit. `rust` e4d959d: Build 50003514072 and Household 50003514174 green; Screens 50003514254 **red on all six**: the walk goes further (61 pictures on the phone, was 42) but Stop watching rightly moves the thing out of Watching and the new walker reports it can't open it again (a limit of Core's screens.py: Stop watching should be a tap it never makes; for Core). `main` stays 0.21.0 as released.

**0.21.0 (beta), the Rust rewrite, released 17 December 2026** (Declan: "release Price Tracker"): main 159a197, tag v0.21.0, https://github.com/plentysoftware/plenty-price-tracker/releases/tag/v0.21.0 (Release run 49959887899; Build 49956739037, Screens 49956739069, Household 49956739018 green on 159a197 on `rust`). Three APKs (arm64 103, armv7 101, x86_64 102), each signed with the Plenty app key (SHA-256 1a5e1a45…d83b, checked with apksigner). It includes c74bf84: backups now carry the recycle bin. 0.1.0 (Kotlin) was released 9 December 2026.

**Moved into the Plenty Apps F-Droid repo** (`plenty-fdroid`, apps.plentysoftware.org/repo, fingerprint DA44D658…469E2A87; Declan, 16 Dec): listed in `apps.txt` and `tools/apps.py` (plenty-fdroid 7946d79), release.yml's `tell-fdroid` job starts its build and the website's. On plentysoftware.org it's one of the Plenty Apps, under Everything else (/apps/price-tracker/); the old /price-tracker/ page sends people there. README, description and topics now match the family (from plenty-fdroid's make_readmes.py and github_settings.py).

**Its old F-Droid repo** (pricetracker.plentysoftware.org, own key 59d36e24…) now shows only a Moved notice (name, description, listing and page point to the Plenty Apps repo) and keeps 0.1.0; nothing new is published there (`fdroid-repo.yml`, by hand, lists only 0.1.x). **Delete it about 17 January 2027:** turn off Pages and remove `fdroid-repo.yml`, `tools/fdroid-repo/`, the FDROID_KEYSTORE secrets and the `pricetracker` DNS record.

Outline: inbox `4-Apps/Price-Tracker/20261217 Plenty Price Tracker Rust outline 1.0.0.md`. The full inventory is docs/REWRITE.md.

## Parity with 0.1.0 (17 Dec 2026)

| 0.1.0 | Rust 0.21.0 |
|---|---|
| App ID, key, names, icon, main activity and Share target, `.SettingsEntry`, channels | Built |
| Watching, Archive, a thing (history, shops, Tell me when, I bought it, Stop, Send to someone, Delete), Add / change, Read the price with me, shared links and `PLENTYPRICE1:` | Built |
| First open, and its "Use Plenty Connect?" when another Plenty app here is joined | Built (the second on 17 Dec) |
| The daily check, its reading (plain, Shopify, the browser out of sight), alerts and quiet time | Built |
| Settings: Price checks, Shops, Notifications, Your data (spreadsheet, file out and in, settings file), Privacy and security, Make it yours, Accessibility, Language, Format, About, Help, Feedback, Recycle bin, Permissions | Built (Permissions has the camera, for scanning) |
| Backups: one a day, newest 7, the folder, Back up now, Restore | Built |
| Backups: Password for backups, a locked backup restored | Built 17 Dec (0.1.0's password carries over) |
| Plenty Connect: join (link, paste), Sync now, leave, ids and shapes, the takeover | Built |
| Plenty Connect: Scan a code, What this app sends, the same household as another app here | Built 17 Dec |
| A change goes shortly (0.1.0's `soon()`) | Built 17 Dec (checked every 5 seconds while open) |
| Other ways to sync: another device (QR pairing, sister apps' pairings, Unpair), a folder (locks, Stop) | Built 17 Dec (0.1.0's pairings and folder carry over) |
| The family door (other Plenty apps ask it) | Built 17 Dec |
| iOS | Held: Android only (Declan, 9 Dec) |
| Kotlin "Every day" backup switch, "Keep" choice | Not offered: one a day, 7 kept (family answer 20) |

## Runs (rust)

- **1e9ff79 (17 Dec, part B follow-ups): all green.** Build 49907973982, Screens 49907973949, Household 49907973946 (e73cdec's Screens 49903561789 and Household 49903561632 finished green too). Plenty Core `pricetracker-core` 826a594.
  1. **A price never comes from an error, blocked or not-found page.** JB Hi-Fi's AirPods page read "$79" on first read: the plain request got 429, the browser out of sight opened the block page, and its biggest number was taken as a guess. Now an answer that isn't 2xx (403, 429, 5xx), a bot check, "too many requests", "attention required" or "access denied" page gives no price: "The shop didn't let Price Tracker read the page right now" (`pt_p_blocked`, in words/changed.json), and the link keeps its last good price. 404, 410 and a "page not found" page (also one answered as 200, by its title and first heading) say "The page is gone". 0.1.0 did the same for the plain request (kept), but took the browser's guess whatever its status (not kept). One exception: a bot check that clears itself in the browser, leaving the page's own product data (not a guess), is still read, because Core's `PlentyWebPage` keeps the challenge's 403 once the real page opens (it never resets the status on a new main-frame load: a Core follow-up worth considering). Tests use saved made-up answers in `crates/logic/samples/` (429, 403 check, 404 and a 200 "not found", each with a price on it); no live calls.
  2. **Archive's card label** joins only the parts that have words ("Test AirPods. JB Hi-Fi"); the label is built in Rust (`views::Card::spoken`) for Watching and Archive.
  3. **After a restore from the bin**, Watching and Settings behind the bin are drawn again at once. The logic already counted a restored thing; the restored Test AirPods may simply have been in Archive (Watching then truly had 0 things), but nothing is left stale now.
  4. **Settings > Shops:** each switch is spoken "Check this shop, JB Hi-Fi", then how it's going (TalkBack adds on or off). Core's `SwitchRow` has a `spoken` label (826a594); a settings switch row's value, never drawn, carries it.

- **e73cdec (17 Dec, part B fix): Build 49903561796 green** (6cb4cae's Build 49900918714 green too); Screens 49903561789 and Household 49903561632 were still running when the phone check ended. The Edit fields re-checked on its APK: 317 px tall, not 500.
- **c1e547a: all green (17 Dec), the screenshot fixes.** Build 49893160703, Screens 49893160688, Household 49893160692 (see Seeded screenshots below).
- **1d15f66: all green (17 Dec).** Build 49871977904 (three debug APKs), Screens 49871978148 (six screen kinds), Household 49871977850. On the way: dee6d52's Build failed on Android clippy (a complex callback type, now `JoinedHere`); 33af5eb's on `cargo fmt`; the Plenty Software row in Settings now opens plentysoftware.org (33af5eb).
- **Screens' pictures were black until 1d15f66.** tools/screens_seed.sh had a stray `'` (in `${1:?…}`) since 97840ab, so nothing was seeded and the step didn't notice; and the app hides itself from screenshots until "Allow screenshots?" is answered. Now the seed fails the check if it breaks, and the made-up person has answered Allow (`shared_prefs/Prefs.xml`, taken over at start). ci-results `screens-rust` at 1d15f66 shows the made-up things.

### Seeded screenshots (ci-results `screens-rust`, 1d15f66, then fixed at c1e547a)

Good: Watching shows 5 made-up things in Price dropped / Went up / No change (On sale, was, yesterday's moves); Archive shows Air fryer (bought, saved $60) and Vacuum (stopped); Settings, Plenty Connect, Paste a join link, Other ways to sync (device, Pair a device, folder, Lock the sync files), Your data, Move your data, Backups and Password for backups, a thing's page (price, history ranges, shops, Tell me when, More, What did you pay?) all draw cleanly.

Fixed on the laptop (17 Dec), all green at **c1e547a**: Build 49893160703 (after a rerun: Maven Central answered 429 Too Many Requests), Screens 49893160688, Household 49893160692. ci-results `screens-rust` at c1e547a shows each:
1. **Password for backups:** Cancel (or Back) in the password dialog puts the switch back off (new `pw-cancelled`).
2. **Settings › Recycle bin** opened the right page all along: the row's middle sat under the bottom bar (Slint reports a row's whole box even when the list shows only part of it), so the walk's tap hit Archive. Plenty Core's tools/screens.py (`pricetracker-core` 5e14f0a) now waits for a scroll to bring such a row up, before tapping the bar's tabs. Shot 017: Recycle bin.
3. **Archive with Bought or Stopped:** the list keeps its cards' height (`alignment: start`); a short list was stretched to fill the screen. Walk shots archive-bought, archive-stopped.
4. **Shop rows:** a time ("7:57 pm") and a price ("AUD $1,449") stay on one line; in Edit, the price goes under the shop's address, so name and address have the full width.
5. **Price history:** the chart fills its box (it was drawn as a square in the middle: Slint's Path keeps its shape unless `fit: fill`); with one price so far a dot and "One price so far: AUD $499 at The Good Guys on 17 October. The chart starts once it changes."; three shops or more list one to a line (side by side they pushed the chart off the card).
6. **Transfer between devices:** Save to a folder (Android's Save as), Send to a device nearby (a QR code over the Wi-Fi with Plenty Core's `lan`, as Plenty Files does; closes once fetched), Scan another device's code (camera, then brought in as a file, a locked one asks its password), What's stored (things, the bin, prices kept, the room on the phone). The QR code now fits a small phone's dialog (its words were cut off).
7. **seed_walk.py:** closes the notification shade and waits out "… isn't responding" before each picture, scrolls by the emulator's own size (it never scrolled), taps Use for a shared link, and pictures Archive's filters and a one-price thing. First open's picture is no longer black (screenshots are allowed before it), but it now shows Watching empty: with the made-up person's settings in place the app starts as an update, and a brand-new first open hides itself from screenshots until Allow is answered.

Next steps: part B on the Pixel.

## Part B (the Pixel): done on the debug build (17 Dec, Pixel 9a)

Used only the `.debug` build (6cb4cae's APK first, then e73cdec's), beside Declan's own app, which wasn't opened. Read the screen as text.

**Checked, working:** first open (Start fresh), Add (name, link typed, a shop read by the page's words, Start watching, the notification question), a thing's page (price, history with "One price so far", shops, Tell me when), Edit and "Save your changes?" (Don't save kept the old name; a new thing with a link asks too), Remove this shop with Undo (Undo brought it back), Delete (the bin explained, Moved to the bin; bring it back from Settings > Recycle bin), Read the price with me (Core's `webpage` screen, then Use the price), Check prices now by hand (a shop that's gone says "The page is gone", "Needs a look" in Shops), a shared shop link into the running app ("What's this link for?", Something new, form filled), Stop watching to Archive, Watching and Archive, the widget (`WatchingWidget` is registered; not added to the home screen). Settings: Price checks (the choice dialog, Cancel), Shops (Check this shop switch toggles), Notifications, Your data's What's stored, Backups (Password for backups: the dialog, Cancel puts the switch back off), Privacy and security, Plenty Connect (a made-up "not a link" is refused: "That isn't a Plenty Connect join link"), Other ways to sync (Pair a device > Show a code draws the code). No notification of its own was posted; the pid's logcat had no errors.

**Fixed:** Edit (and any short Add form) stretched the name and link fields to 400 to 500 px tall (the free room was shared out among them). Capped the two fields' height (6cb4cae a spacer, not enough; e73cdec the cap), re-checked on the next build's APK (Build 49903561796).

**Not checked, and why:**
- The update over 0.1.0: it would mean touching Declan's real Price Tracker. For Declan.
- Pairing with a phone on 0.1.0 and with a Rust one, Scan a code (camera), Scan the QR code: need a second phone or the camera. For Declan.
- Overnight: the check at about 7 am and its notifications.
- Your data's export, import, transfer, spreadsheet, Backups' folder and Restore, Sync through a folder: they open Android's file picker or share sheet, which the phone rules forbid.
- Help, Send feedback, About links, Plenty Software, Read the privacy policy: they open the browser.
- Send to someone (share sheet).
- Screenshots: they're black on the phone until "Allow screenshots?" is answered in Privacy and security (Hide from screenshots is on at first), so looks weren't judged, only the text tree.

**To look at (not fixed, couldn't tell):**
- Fixed on the laptop after the phone check, all green at **1e9ff79** (see Runs): the four below.
- uiautomator's plain `dump` served a stale tree after a dialog opened; `dump --windows` was right.

- [ ] An update over 0.1.0 keeps everything (things, pictures, the bin, settings, cookies, pairings, the backup password): Declan
- [ ] Pair with a phone on 0.1.0 and with a Rust one; a folder; Scan a code; What this app sends: Declan
- [ ] Overnight: the check at about 7 am, and its notifications: Declan
- [x] Release note and new screenshots (17 Dec, 0.21.0 released; the checks above are still for Declan after updating)

## Decisions made for Declan

1. Each shop gets a Check this shop switch, and Privacy and security gets Product pictures (answer 27).
2. A new Watching widget (Make it yours › Widgets).
3. Price reading stays in the app's engine until a second app needs it in Core.
4. The daily check is an hourly job that waits for the hour; 0.1.0's `price-checks` work is cancelled at takeover.
5. Shops that turn plain requests away are read in Core's shell `webpage`; Read the price with me uses its web screen.
6. Other ways to sync sends things and settings whatever What this app sends says, as 0.1.0 did; pictures stay on each phone.
- 17 Dec, Declan ("all yes"): **every app's backup carries the bin.** The backup file (the app's own file) gains a top-level `bin` list (each binned thing with when it was binned), which 0.1.0 passes over; Restore puts each back in the bin with its time (not a thing that's here already, nor one 30 days old), and no longer revives a thing waiting in this phone's bin. Also: Screens pictures keep showing the app already set up for first open; the privacy round's design calls are accepted as in Plenty Core's STATUS.

## Known limits

- Bunnings turned the app away in the emulator check: Read the price with me, or Type the price.
