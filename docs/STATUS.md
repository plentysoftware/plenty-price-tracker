# Plenty Price Tracker: status

## Version

0.1.0 (beta), released 9 December 2026 (tag v0.1.0, APK on GitHub). Website has download links. Shared code: plenty-apps a1d4cc4.

## Next

- Own F-Droid repo (pricetracker.plentysoftware.org): built (.github/workflows/fdroid-repo.yml), waiting for Declan to set the repo key, Pages and DNS. Then add F-Droid buttons to the README and website.
- Plenty Connect sync once the server and shared code know Price Tracker.

## Held (waiting for Declan's go)

- iOS version (Declan, 9 Dec 2026: Android only for now, iOS later).

## Known limits

- Read correctly in the emulator check: JB Hi-Fi, Harvey Norman and The Good Guys. Bunnings turned the app away. For those: Read the price with me, or Type the price.
- Plenty Connect sync waits for the server and shared code to know Price Tracker (docs/PLENTY-CONNECT-HANDOVER.md). Until then the app says the server needs an update.

## Click-test first

1. Share a JB Hi-Fi, Harvey Norman and The Good Guys page from the browser: does each price come up?
2. Leave it overnight: does the daily check run at about 7 am, and do notifications come?
3. Settings tab, and back to Watching.

## For the Plenty Connect chat

See docs/PLENTY-CONNECT-HANDOVER.md.
