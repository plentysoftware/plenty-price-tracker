# Plenty Price Tracker: status

## Version

0.1.0 (beta, Kotlin) released 9 December 2026 on `main`. **0.21.0, the Rust rewrite, is on `rust`**: part A done on the laptop, parity with 0.1.0 built and green at 1d15f66, the screenshot fixes green at c1e547a (17 Dec), part B (the Pixel) next. Outline: inbox `4-Apps/Price-Tracker/20261217 Plenty Price Tracker Rust outline 1.0.0.md`. The full inventory is docs/REWRITE.md.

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

## Part B (the Pixel): checklist

- [ ] An update over 0.1.0 keeps everything (things, pictures, the bin, settings, cookies, pairings, the backup password)
- [ ] Every screen in docs/REWRITE.md, Settings' pages, the widget
- [ ] Pair with a phone on 0.1.0 and with a Rust one; a folder; Scan a code; What this app sends
- [ ] Overnight: the check at about 7 am, and its notifications
- [ ] Fix, green build, screenshots (made-up data), STATUS, REWRITE, the release note, the card, the log

## Decisions made for Declan

1. Each shop gets a Check this shop switch, and Privacy and security gets Product pictures (answer 27).
2. A new Watching widget (Make it yours › Widgets).
3. Price reading stays in the app's engine until a second app needs it in Core.
4. The daily check is an hourly job that waits for the hour; 0.1.0's `price-checks` work is cancelled at takeover.
5. Shops that turn plain requests away are read in Core's shell `webpage`; Read the price with me uses its web screen.
6. Other ways to sync sends things and settings whatever What this app sends says, as 0.1.0 did; pictures stay on each phone.

## Known limits

- Bunnings turned the app away in the emulator check: Read the price with me, or Type the price.
