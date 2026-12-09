# For the Plenty Connect chat: Plenty Price Tracker

From the Price Tracker chat, 9 December 2026. The app side is built and waiting: it checks `GET /api/v1/hello` and starts syncing by itself once `pricetracker` is in `features` or `collections`. Until then it shows "Your Plenty Connect server needs an update before it can keep Price Tracker's things." and sends nothing.

**What it is:** part of Plenty Software, its own thing like Restock, **not one of Plenty Apps**. It uses the shared code and Plenty Connect. Declan: the server only saves the list, configuration and settings. **It must never look up a product or a price.**

| | |
|---|---|
| Repo | `plentysoftware/plenty-price-tracker` |
| App ID | `org.plentysoftware.pricetracker` (app key `pricetracker`) |
| Name | Plenty Price Tracker, home screen "Price Tracker" |
| Colours | bar `#0A6661`, accent `#FFC93C` |
| Icon | `docs/icon.svg` in the repo |

Line numbers below were read on 9 December and may have moved.

## 1. Server (`plenty-connect`)

**`src/store.mjs`**
- `COLLECTIONS`: `pricetracker: 'Prices being watched, price history and Price Tracker settings',`
- `PRIVATE_ONLY`: add `'pricetracker'`. Its records are only ever their owner's.

**`src/api.mjs`**
- `APP_NAMES` (line 60): `pricetracker: 'Plenty Price Tracker'`
- `FEATURES` (line 76): add `'pricetracker'`
- `mayMakeId` (line 664): no change needed. Ids start with the person id, so `PERSON_FIRST` already covers them.
- `recordLabel` (line 1835): `if (coll === 'pricetracker') return d.kind === 'settings' ? 'Price Tracker settings' : String(d.name ?? '').slice(0, 120);`

**Records.** Two kinds, both `share: "private"`, sent with `lastWins: true`:

| Id | Data |
|---|---|
| `<person id>.t-<thing id>` | `{"kind":"thing", …}` |
| `<person id>.settings` | `{"kind":"settings","changed":<ms>,"settings":{…}}`, the app's settings file (never secrets) |

A thing:

```json
{
  "kind": "thing", "id": "uuid", "name": "Laptop",
  "links": [{
    "id": "uuid", "url": "https://www.jbhifi.com.au/products/x", "shop": "JB Hi-Fi",
    "price": 1299, "was": 1449, "inStock": true, "currency": "AUD", "manual": false,
    "history": [[1765200000000, 1449], [1765300000000, 1299]]
  }],
  "alerts": {"below": 1250, "sale": true, "any": true, "lowest": true, "stock": false},
  "archived": "", "archivedAt": 0, "paid": null, "paidShop": "",
  "image": "https://…", "created": 1765200000000, "updated": 1765300000000
}
```

- `archived` is `""` (watching), `"bought"` or `"stopped"`.
- `history` is `[when in ms, price]`, only when the price changed, at most 500 a link. Up to 20 links. Well under the 2 MB record limit.
- The ids belong to the person, not the phone, so there's nothing for `ConnectRestore` to move on a reinstall.
- **The server must not fetch `url` or `image`,** on the web page either (the web page shows links as text or plain links, with no picture).

**Deleting:** an ordinary `deleted: true`; Recently deleted for 30 days as usual.

**Download (`src/download.mjs`):** a `pricetracker` case giving one file the app can restore: `{"app":"pricetracker","version":1,"things":[every record of kind "thing"]}` as `.json`. Leave settings out of it. `COLL_FILE` in `public/app.js` (line 111): `pricetracker: '.json file Price Tracker can restore'`.

**Web page (`public/app.js`):** `APP_NAMES` (line 105). A read-only list is enough for now: name, best price, shop, and whether it's watching or archived. Each person sees only their own.

**Tests:** a thing and the settings record save and come back; a `share` other than private is kept private; another person can't see or write them (`taken`); deleting; the download round-trips.

## 2. Shared code (`plenty-apps`)

- **`PlentyApps.kt`:** `const val PRICE_TRACKER = "org.plentysoftware.pricetracker"`, and add it to the end of `SYNCING`.
- **`commons/src/main/AndroidManifest.xml`, `<queries>`** (after line 50): `org.plentysoftware.pricetracker` and `org.plentysoftware.pricetracker.debug`. Without this, the other Plenty apps can't see it, so one QR scan doesn't offer it.
- **`connect/ConnectFamily.kt` `whatItSyncs`** (line 115): `PlentyApps.PRICE_TRACKER -> R.string.plenty_connect_syncs_pricetracker`. Today it falls through to Maps' words.
- **`plenty_connect_strings.xml`:** `<string name="plenty_connect_syncs_pricetracker">What you watch, price history and settings (the server never looks up prices)</string>`
- **`tools/household_check.mjs`** (line 18): `pricetracker: ['pricetracker']`. **`tools/household.mjs`** (lines 334 and 346): seeds like Weather's (`PER_DEVICE_IDS` false).
- **`docs/PLENTY-STANDARD.md` §1 and §3:** add Price Tracker under "Separate brands": its own spot on the website; follows the standard for the look, Settings, Plenty Connect and phone-to-phone sync; Settings is a bottom tab at Declan's request.

When that's on `main`, tell the Price Tracker chat: it moves to the new shared code and turns its Household check back on.

## 3. Plenty Connect app (`plenty-connect/android`)

- **`AdminActivity.kt`** (line 1255, app names): `"pricetracker" -> "Plenty Price Tracker"`

## 4. Website and F-Droid

**`plentysoftware.org`:** its own place beside Restock, not inside Plenty Apps.
- A third door on `public/index.html`, and a page at `/price-tracker/` like `/restock/`, with `docs/icon.svg` copied to `public/brand/price-tracker.svg`.
- Nav, footer, the page description and the privacy page where they list apps.

Words for the door:

> **Price Tracker**
> *Watch a price at every shop. Buy when it's right.*
> Found what you want? Add a link from each shop that has it. Price Tracker checks the prices every day and tells you when one moves.
> - Any shop's website, side by side
> - Tells you when it drops, goes on sale or hits your price
> - Checked by your phone: nobody sees what you're watching

**F-Droid:** Declan to confirm. The Price Tracker chat suggested the Plenty repo rather than a new one, so there's no extra key. If so: an entry in `plenty-fdroid/tools/apps.py` so the repo picks it up, kept out of the "Part of Plenty Apps" rows and the Plenty Apps site pages. It's signed with the same release key.

## 5. Order

1. Server, shared code and the Connect app, in the next Plenty Connect release.
2. Website and F-Droid, once Price Tracker 0.1.0 is out.
3. Back to the Price Tracker chat for the new shared code.
