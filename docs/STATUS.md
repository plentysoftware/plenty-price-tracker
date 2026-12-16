# Plenty Price Tracker: status

## Version

0.1.0 (beta, Kotlin) released 9 December 2026 on `main`. **0.21.0, the Rust rewrite, is on `rust`**: part A done on the laptop, parity with 0.1.0 built (17 Dec), part B (the Pixel) next. Outline: inbox `4-Apps/Price-Tracker/20261217 Plenty Price Tracker Rust outline 1.0.0.md`. The full inventory is docs/REWRITE.md.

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

- 97840ab (other ways to sync, Screens seeding): Build 49857150251 failed on one missing import in a logic test (the app itself built: Screens build job green); fixed in d41f8ef with the rest of the parity work, whose Build, Screens and Household runs are the next thing to check. Next steps: see that run green, look at the seeded screenshots in ci-results `screens-rust`, then part B.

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
