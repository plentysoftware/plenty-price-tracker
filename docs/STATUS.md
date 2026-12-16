# Plenty Price Tracker: status

## Version

0.1.0 (beta, Kotlin) released 9 December 2026 on `main`. **0.21.0, the Rust rewrite, is being built on `rust`** (part A on the laptop, part B on the phone). Outline: inbox `4-Apps/Price-Tracker/20261217 Plenty Price Tracker Rust outline 1.0.0.md`.

## Where the rewrite is (part A)

- [x] 1. Outline
- [x] 2. Engine with tests (`crates/pricetracker`: 62 tests, 0.1.0's vectors and its file shapes)
- [x] 3. Core pieces (`pricetracker-core`: shell `webpage`, Check green)
- [ ] 4. App: `crates/logic` done (tests green on GitHub); `crates/app`, `android/`, build.yml, release.yml written, first Build under way
- [ ] 5. Plenty Connect: nothing needed (server already keeps `pricetracker`)

## Paused for heat (17 Dec 2026): exactly where part A is

- `rust` at d056adb (pushed): clippy for Android's two errors fixed (Settings' empty `More` state removed, `Undo::Link` boxed). Build 49829345521 on 1a250ac had passed fmt, clippy, the engine's and logic's tests and the app's own tests, and stopped only at Clippy for Android.
- Running on GitHub for d056adb: Build 49831354504, Screens 49831354465, Household 49831354459. Don't cancel them.
- `pricetracker-core` at e44a4e1 already holds Core `main` (e4b2608, 0.28.0): nothing to merge yet. Check again before finishing.
- Next on resume: read Build 49831354504's result; fix anything (`gh run view <id> --log-failed`) in one batch; once Build is green, look at Screens and Household; then STATUS, REWRITE, the card and the inbox log. release.yml is ready for the Plenty Apps F-Droid repo and isn't run.
- For part B: Screens on main seeded sample things (tools/screens_seed.sh); the Rust Screens doesn't seed yet, like Recipes'.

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
