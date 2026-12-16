# Plenty Price Tracker: status

## Version

0.1.0 (beta, Kotlin) released 9 December 2026 on `main`. **0.21.0, the Rust rewrite, is being built on `rust`** (part A on the laptop, part B on the phone). Outline: inbox `4-Apps/Price-Tracker/20261217 Plenty Price Tracker Rust outline 1.0.0.md`.

## Where the rewrite is (part A)

- [x] 1. Outline
- [x] 2. Engine with tests (`crates/pricetracker`: 62 tests, 0.1.0's vectors and its file shapes)
- [x] 3. Core pieces (`pricetracker-core`: shell `webpage`, Check green; Core main 0.29.0 merged in)
- [x] 4. App: `crates/logic`, `crates/app`, `android/`, build.yml, release.yml; Build, Screens and Household green
- [x] 5. Plenty Connect: nothing needed (server already keeps `pricetracker`)

## Part A: done (17 Dec 2026)

- `rust` green on ed10eec: Build 49843730142 (fmt, clippy, the engine's, logic's and app's tests, licences, clippy for Android, three debug APKs), Screens 49843730400 (six screens), Household 49843730410 (joined The Testers, no problems). Then 4cece3d moves Plenty Core to `pricetracker-core` 4e36fb1, with Core `main` 0.29.0 merged in (Core's version not bumped here), all green again: Build 49849253472, Screens 49849253493, Household 49849253488, Core Check 49849231931.
- Fixes in this stretch: clippy for Android (d056adb); a `plentyconnect://join` link now opens Join Plenty Connect with the link filled in and a Join button (34aeaf3); the opening intent is read again when Android makes the screen afresh, so a join link or the app-settings button works while the app is already open (ed10eec).
- Release (release.yml) is ready for the Plenty Apps F-Droid repo through the shared workflow (7eb1527) and isn't run. The main session releases Core and the app.

## Part B (the Pixel): checklist

- [ ] An update over 0.1.0 keeps everything (things, pictures, the bin, settings, WebView cookies; 0.1.0's WorkManager jobs cancelled)
- [ ] Every screen in docs/REWRITE.md: Watching, Archive, Settings, a thing, Add / change (Save your changes?), Read the price with me, a shared link and `PLENTYPRICE1:`, Send to someone, Delete and Remove this shop with Undo, First open, the Watching widget
- [ ] Settings: Price checks, Shops (Check this shop), Notifications, Your data (spreadsheet, file out and in), Backups, Privacy and security (Product pictures), Plenty Connect (join link)
- [ ] Overnight: the check at about 7 am, and its notifications
- [ ] Other ways to sync (another device, a folder): wire into the Rust app, or hold
- [ ] Screens on main seeded sample things (tools/screens_seed.sh); the Rust Screens doesn't yet (like Recipes'): seed the Rust app's files, or leave it
- [ ] Fix, green build, screenshots (made-up data), STATUS, REWRITE, the release note, the card, the log

## Decisions made for Declan

1. Each shop gets a Check this shop switch (Settings › Price tracking › Shops), and Privacy and security gets Product pictures (answer 27).
2. A new Watching widget (Make it yours › Widgets).
3. Price reading stays in the app's engine until a second app needs it in Core.
4. The daily check is an hourly WorkManager job that waits for the hour; 0.1.0's `price-checks` work is cancelled at takeover.
5. Shops that turn plain requests away are read in Core's new shell `webpage` (a hidden WebView), and Read the price with me uses its web screen.

## Held (waiting for Declan's go)

- iOS version (Declan, 9 Dec 2026: Android only for now).

## Known limits (0.1.0)

- Bunnings turned the app away in the emulator check: Read the price with me, or Type the price.
