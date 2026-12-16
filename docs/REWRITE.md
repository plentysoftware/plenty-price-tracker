# Plenty Price Tracker 0.21.0: the rewrite's inventory

Everything 0.1.0 (Kotlin) did, and where the Rust app does it. This is the definition of done (Standard §19.2). Tick
each line on the Pixel in part B.

## Identity

- [x] App ID `org.plentysoftware.pricetracker`, the Plenty Apps key, names Plenty Price Tracker / Price Tracker, the price-tag icon (`android/`)
- [x] Version 0.21.0, version codes 101 / 102 / 103 (above 0.1.0's 1)
- [x] 0.1.0's main activity `org.plentysoftware.pricetracker.MainActivity` kept (an alias), with the Share target "Watch the price"
- [x] `.SettingsEntry` (Android's app-settings button) opens Settings
- [x] Notification channels `prices`, `prices_quiet`, `problems` kept
- [ ] Checked on the Pixel: an update over 0.1.0 keeps everything

## Screens

- [x] Watching: search, Check prices now, sort (What changed first, Name, Price lowest first, Newest first), chips All · Dropped · On sale · Went up, groups, cards with picture, price, shop, status, the + button, empty screen
- [x] Archive: "N things · saved $X so far", chips All · Bought · Stopped, Bought / Stopped watching groups
- [x] Settings as the third tab
- [x] A thing: picture, pill, best price, line; history 30 days · 3 months · All with a line per shop, the dashed own price, lowest/highest; shops (Open the shop's page, Read the price with me, Type the price, Check it by itself, Remove this shop with Undo); Tell me when; I bought it (where, what was paid), Stop watching, Watch again; ⋮ Check prices now, Send to someone (QR code, or the links through any app), Delete (bin with Undo)
- [x] Add / change: name, links (paste, type, shared; each price read as it's added, the shop's name for it filled in), Tell me when (new), one pinned Start watching / Save, Save your changes?
- [x] Read the price with me (Plenty Core's web screen) → Is it $X? · Yes · No, I'll type it
- [x] A shared link: Something new, or another shop for a thing being watched; a `PLENTYPRICE1:` thing from another phone is added
- [x] First open (one screen, Join Plenty Connect); not shown after the takeover

## Settings (0.1.0's keys and defaults)

- [x] Price checks: `every_hours` 24 (12, 24, 168, 0), `check_hour` 7, `wifi_only` off, Last full check, the battery note
- [x] Shops: each shop and how it's going (new: Check this shop)
- [x] Notifications: `new_sale`, `new_any`, `new_lowest` on, `new_stock` off; `together` off; `quiet` on 21–7; `say_unreadable` on
- [x] Your data: Save prices as a spreadsheet; the app's file out and in (0.1.0's backups read)
- [x] Backups: one a day, newest 7 (answer 20); 0.1.0's folder carries over when Every day was on
- [x] Privacy and security: Product pictures (new, answer 27)
- [x] `sort` kept, not shown in Settings
- [x] Other ways to sync: Sync with another device (show or scan a QR code, the paired devices, pairings from the sister apps, Sync now, Unpair) and Sync through a folder (choose it, locked with the backup password, its own or none, Sync now, Stop), 0.1.0's ids and shapes (`crates/logic/src/devices.rs`), 0.1.0's pairings and folder taken over (`plenty_connect_othersync`), a round at each whole 15 minutes and after each sync
- [x] Backups: Password for backups (0.1.0's `PlentyBackupLock`, carried over from the Keystore): every backup locked with it; a locked file asks for its password on Restore

## Checks and notifications

- [x] The daily check at about the hour (hourly job; Android may wait), the half-period rule, longest-waiting first, 8 minutes in the background, offline stops it
- [x] A plain request, then Shopify's data, then Android's browser out of sight for bot checks and script-drawn prices, staying on the shop's site
- [x] The wild jump's second look; offline isn't the shop's fault; three failures said once
- [x] Alerts: my price, sale, any change, lowest yet, back in stock; all in one notification when asked or more than four; quiet time without a sound
- [ ] On the Pixel overnight: the check runs at about 7 am and notifications come

## Data and sync

- [x] The takeover of `things.json` (with each link's notes, rev, dirty), `pictures/`, `deleted_things.txt`, the bin, `tracker_prefs`, `Prefs`, `tracker_checks`, `tracker_backup`, `tracker_sync`; 0.1.0's WorkManager jobs cancelled
- [x] Plenty Connect: `pricetracker`, `<person>.t-<id>` and `<person>.settings`, private, the newer wins with both histories kept, Kotlin phones and Rust phones together
- [x] Plenty Connect's page as 0.1.0's: What this app sends (things, settings; 0.1.0's `send_*` taken over), Scan a code (the camera, asked when first needed), the same household as another Plenty app here (welcome back)
- [x] A change goes to Plenty Connect and the other devices shortly (0.1.0's `soon()`), not only at the hourly check
- [x] The family door (other Plenty apps ask whether it's joined, to sync, for a join code, its pairings)
- [x] WebView cookies: the same folder as 0.1.0's
- [x] Household check on GitHub (household.yml): joined and every screen gone through, no problems (run 49843730410)
- [x] Screens with made-up sample things (tools/screens_seed.sh: first open's picture, then 0.1.0's file taken over, then a thing's page and adding one)

## New in 0.21.0 (decisions made for Declan)

- [x] Check this shop (Settings › Shops) and Product pictures (Privacy and security): answer 27
- [x] The Watching widget
- [x] Delete straight to the bin with Undo; Remove this shop with Undo; the family's words
