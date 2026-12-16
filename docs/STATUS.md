# Plenty Price Tracker: status

## Version

0.1.0 (beta, Kotlin) released 9 December 2026 on `main`. **0.21.0, the Rust rewrite, is being built on `rust`** (part A on the laptop, part B on the phone). Outline: inbox `4-Apps/Price-Tracker/20261217 Plenty Price Tracker Rust outline 1.0.0.md`.

## Where the rewrite is (part A)

- [x] 1. Outline
- [x] 2. Engine with tests (`crates/pricetracker`: 62 tests, 0.1.0's vectors and its file shapes)
- [x] 3. Core pieces (`pricetracker-core`: shell `webpage`, Check green)
- [ ] 4. App: `crates/logic` done (tests green on GitHub); `crates/app`, `android/`, build.yml, release.yml written, first Build under way
- [ ] 5. Plenty Connect: nothing needed (server already keeps `pricetracker`)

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
