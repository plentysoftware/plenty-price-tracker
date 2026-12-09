package org.plentysoftware.pricetracker

import org.json.JSONArray
import org.json.JSONObject
import java.util.UUID

fun newId(): String = UUID.randomUUID().toString()
fun JSONArray?.objects(): List<JSONObject> = if (this == null) emptyList() else (0 until length()).mapNotNull { optJSONObject(it) }
private fun JSONObject.money(key: String): Double? = if (!has(key) || isNull(key)) null else optDouble(key, Double.NaN).takeIf { !it.isNaN() && it > 0 && it < MAX_PRICE }
private const val MAX_PRICE = 1e9

/** What a shop's page said: its price, and anything else worth knowing. [guess]: read from the page's words, so it may be wrong. */
data class Reading(
    val price: Double,
    val was: Double? = null,
    val inStock: Boolean? = null,
    val name: String = "",
    val image: String = "",
    val currency: String = "",
    val guess: Boolean = false,
)

/** Why a price couldn't be read. */
enum class Problem(val key: String) {
    /** The phone had no internet, or the shop's site didn't answer: not the link's fault. */
    OFFLINE("offline"),
    /** The shop turned the app away ("are you a robot?"). */
    BLOCKED("blocked"),
    /** The page is gone. */
    GONE("gone"),
    /** The page opened, but there's no price on it the app can find. */
    NO_PRICE("no-price"),
    /** The price is wildly different from last time: waiting for a second look. */
    ODD("odd"),
    /** Not a web page on the internet. */
    NOT_WEB("not-web");

    companion object {
        fun of(key: String) = values().firstOrNull { it.key == key }
    }
}

/** A price at a moment: kept when the price changes. */
data class Point(val at: Long, val price: Double)

/** One shop's page for a thing. */
data class Link(
    val id: String = newId(),
    val url: String,
    val shop: String,
    val price: Double? = null,
    /** The "was" price the shop shows while it's on sale. */
    val was: Double? = null,
    val inStock: Boolean? = null,
    val currency: String = "",
    val history: List<Point> = emptyList(),
    /** The person types this one's price: it's never checked. */
    val manual: Boolean = false,
    // ---- this phone's own (never sent anywhere)
    val checked: Long = 0,
    val problem: String = "",
    val fails: Int = 0,
    val odd: Double? = null,
    val guess: Boolean = false,
) {
    val onSale get() = price != null && was != null && was > price

    /** The price as of [at], from the history (null before the first). */
    fun priceAt(at: Long): Double? = history.lastOrNull { it.at <= at }?.price

    /** After a check that read a price. A wild jump (to under a fifth, or over five times) waits for a second look. */
    fun read(r: Reading, now: Long): Link {
        val old = price
        val wild = old != null && (r.price < old / 5 || r.price > old * 5)
        if (wild && odd != r.price) return copy(checked = now, problem = Problem.ODD.key, odd = r.price)
        return copy(
            price = r.price, was = r.was?.takeIf { it > r.price }, inStock = r.inStock,
            currency = r.currency.ifEmpty { currency }, history = addPoint(history, Point(now, r.price)),
            checked = now, problem = "", fails = 0, odd = null, guess = r.guess,
        )
    }

    /** After a check that couldn't. Being offline doesn't count against the shop. */
    fun failed(p: Problem, now: Long): Link =
        if (p == Problem.OFFLINE) copy(problem = if (problem.isEmpty()) p.key else problem)
        else copy(checked = now, problem = p.key, fails = fails + 1)

    /** A price the person typed. */
    fun typed(p: Double, now: Long) = copy(price = p, was = null, history = addPoint(history, Point(now, p)), checked = now, problem = "", fails = 0, odd = null, guess = false)

    fun toJson(local: Boolean): JSONObject = JSONObject()
        .put("id", id).put("url", url).put("shop", shop).put("price", price ?: JSONObject.NULL).put("was", was ?: JSONObject.NULL)
        .put("inStock", inStock ?: JSONObject.NULL).put("currency", currency).put("manual", manual)
        .put("history", JSONArray(history.map { JSONArray().put(it.at).put(it.price) }))
        .apply {
            if (local) put("checked", checked).put("problem", problem).put("fails", fails).put("odd", odd ?: JSONObject.NULL).put("guess", guess)
        }

    companion object {
        const val MAX_POINTS = 500

        /** Adds a point when the price changed (the newest [MAX_POINTS] are kept). */
        fun addPoint(h: List<Point>, p: Point): List<Point> = if (h.lastOrNull()?.price == p.price) h else (h + p).takeLast(MAX_POINTS)

        /** Two phones' histories as one, in order, without repeats of the same price. */
        fun merge(a: List<Point>, b: List<Point>): List<Point> {
            val out = ArrayList<Point>()
            for (p in (a + b).distinct().sortedBy { it.at }) if (out.lastOrNull()?.price != p.price) out.add(p)
            return out.takeLast(MAX_POINTS)
        }

        /** Null for anything that isn't a web page (a file from somewhere else can't slip another kind of address in). */
        fun fromJson(o: JSONObject): Link? {
            val url = Web.clean(o.optString("url")) ?: return null
            val points = o.optJSONArray("history")?.let { a ->
                (0 until a.length()).mapNotNull { i ->
                    val p = a.optJSONArray(i) ?: return@mapNotNull null
                    val price = p.optDouble(1, Double.NaN)
                    if (price.isNaN() || price <= 0 || price >= MAX_PRICE || p.optLong(0) <= 0) null else Point(p.optLong(0), price)
                }
            }.orEmpty().sortedBy { it.at }.takeLast(MAX_POINTS)
            return Link(
                id = o.optString("id").takeIf { it.length in 1..64 } ?: newId(),
                url = url,
                shop = o.optString("shop").take(60).ifEmpty { Web.shopName(url) },
                price = o.money("price"), was = o.money("was"),
                inStock = if (o.has("inStock") && !o.isNull("inStock")) o.optBoolean("inStock") else null,
                currency = o.optString("currency").takeIf { it.matches(Regex("[A-Z]{3}")) }.orEmpty(),
                history = points, manual = o.optBoolean("manual"),
                checked = o.optLong("checked"), problem = o.optString("problem").take(20), fails = o.optInt("fails").coerceAtLeast(0),
                odd = o.money("odd"), guess = o.optBoolean("guess"),
            )
        }
    }
}

/** When to tell the person about a thing. [below]: at this price or less (null: off). */
data class Alerts(
    val below: Double? = null,
    val sale: Boolean = true,
    val any: Boolean = true,
    val lowest: Boolean = true,
    val stock: Boolean = false,
) {
    fun toJson(): JSONObject = JSONObject().put("below", below ?: JSONObject.NULL).put("sale", sale).put("any", any).put("lowest", lowest).put("stock", stock)

    companion object {
        fun fromJson(o: JSONObject?) = if (o == null) Alerts() else
            Alerts(o.money("below"), o.optBoolean("sale", true), o.optBoolean("any", true), o.optBoolean("lowest", true), o.optBoolean("stock"))
    }
}

/** Something to buy, and every shop's page for it. */
data class Thing(
    val id: String = newId(),
    val name: String = "",
    val links: List<Link> = emptyList(),
    val alerts: Alerts = Alerts(),
    /** "" (watching), [BOUGHT] or [STOPPED]. */
    val archived: String = "",
    val archivedAt: Long = 0,
    val paid: Double? = null,
    val paidShop: String = "",
    val image: String = "",
    val created: Long = System.currentTimeMillis(),
    val updated: Long = System.currentTimeMillis(),
    // ---- this phone's own
    val rev: Long = 0,
    val dirty: Boolean = true,
) {
    val watching get() = archived.isEmpty()

    /** Links whose prices can be compared: the ones in the first price's currency. */
    private fun comparable(): List<Link> {
        val priced = links.filter { it.price != null }
        val cur = priced.firstOrNull()?.currency.orEmpty()
        return priced.filter { it.currency == cur || it.currency.isEmpty() || cur.isEmpty() }
    }

    /** The cheapest shop now (one that has it, if any do). */
    fun best(): Link? {
        val all = comparable()
        return all.filter { it.inStock != false }.ifEmpty { all }.minByOrNull { it.price!! }
    }

    fun lowestEver(): Double? = comparable().flatMap { l -> l.history.map { it.price } + listOfNotNull(l.price) }.minOrNull()
    fun highestEver(): Double? = comparable().flatMap { l -> l.history.map { it.price } + listOfNotNull(l.price) }.maxOrNull()

    /** The best price when it was first watched. */
    fun firstBest(): Double? {
        val firsts = comparable().mapNotNull { l -> l.history.firstOrNull() }
        val start = firsts.minOfOrNull { it.at } ?: return null
        return firsts.filter { it.at <= start + DAY }.minOfOrNull { it.price }
    }

    /** What you saved: the best price when you started watching, less what you paid (null when there's nothing to say). */
    fun saved(): Double? = paid?.let { p -> firstBest()?.let { it - p } }?.takeIf { it > 0.005 }

    /** A change in the best price. */
    data class Change(val at: Long, val by: Double)

    /**
     * The latest change in the best price in the last [days] days, or null. A shop newly added isn't a change: only
     * shops that already had a price are compared, before and after.
     */
    fun lastChange(now: Long, days: Int = 7): Change? {
        val all = comparable()
        val times = all.flatMap { l -> l.history.drop(1).map { it.at } }.filter { it >= now - days * DAY && it <= now }.distinct().sortedDescending()
        for (t in times) {
            val had = all.filter { it.priceAt(t - 1) != null }
            val before = had.mapNotNull { it.priceAt(t - 1) }.minOrNull() ?: continue
            val after = had.mapNotNull { it.priceAt(t) }.minOrNull() ?: continue
            if (Math.abs(after - before) > 0.004) return Change(t, after - before)
        }
        return null
    }

    /** Whether a shop's price can't be read and the person should have a look. */
    val needsLook get() = links.any { !it.manual && it.problem.isNotEmpty() && it.problem != Problem.OFFLINE.key && (it.price == null || it.fails >= 3) }

    fun matches(q: String): Boolean = q.isBlank() || name.contains(q.trim(), true) || links.any { it.shop.contains(q.trim(), true) }

    /** How it's kept on Plenty Connect, other phones and in backups. */
    fun data(): JSONObject = JSONObject()
        .put("kind", "thing").put("id", id).put("name", name).put("links", JSONArray(links.map { it.toJson(false) })).put("alerts", alerts.toJson())
        .put("archived", archived).put("archivedAt", archivedAt).put("paid", paid ?: JSONObject.NULL).put("paidShop", paidShop)
        .put("image", image).put("created", created).put("updated", updated)

    fun toJson(): JSONObject = data().put("links", JSONArray(links.map { it.toJson(true) })).put("rev", rev).put("dirty", dirty)

    /**
     * This thing as it came from another phone of yours ([theirs] won), with this phone's own notes about each link
     * kept, and both phones' price histories together.
     */
    fun takeIn(theirs: Thing): Thing = theirs.copy(id = id, links = theirs.links.map { t ->
        val mine = links.firstOrNull { it.id == t.id } ?: return@map t
        t.copy(history = Link.merge(mine.history, t.history), checked = mine.checked, problem = if (t.price != mine.price) "" else mine.problem, fails = if (t.price != mine.price) 0 else mine.fails, odd = null, guess = mine.guess)
    })

    companion object {
        const val BOUGHT = "bought"
        const val STOPPED = "stopped"
        const val MAX_LINKS = 20
        const val DAY = 24 * 60 * 60 * 1000L
        private val ID = Regex("[A-Za-z0-9-]{1,64}")

        fun fromJson(o: JSONObject): Thing = Thing(
            id = o.optString("id").takeIf { ID.matches(it) } ?: newId(),
            name = o.optString("name").take(200),
            links = o.optJSONArray("links").objects().take(MAX_LINKS).mapNotNull(Link::fromJson).distinctBy { it.id },
            alerts = Alerts.fromJson(o.optJSONObject("alerts")),
            archived = o.optString("archived").takeIf { it == BOUGHT || it == STOPPED }.orEmpty(),
            archivedAt = o.optLong("archivedAt"),
            paid = o.money("paid"),
            paidShop = o.optString("paidShop").take(60),
            image = Web.clean(o.optString("image")).orEmpty(),
            created = o.optLong("created").takeIf { it > 0 } ?: System.currentTimeMillis(),
            updated = o.optLong("updated").takeIf { it > 0 } ?: System.currentTimeMillis(),
            rev = o.optLong("rev"),
            dirty = o.optBoolean("dirty", true),
        )
    }
}

/** What to tell the person after a check: one [Told] for each thing with something to say. */
object Decide {
    enum class Why { BELOW, SALE, LOWEST, STOCK, DOWN, UP, UNREADABLE }

    data class Told(val thing: Thing, val why: List<Why>, val link: Link?, val before: Double?)

    /** [before] and [after] are the same thing before and after a check. */
    fun about(before: Thing, after: Thing, problems: Boolean): Told? {
        if (!after.watching) return null
        val a = after.alerts
        val was = before.best()?.price
        val best = after.best()
        val now = best?.price
        val why = ArrayList<Why>()
        fun old(l: Link) = before.links.firstOrNull { it.id == l.id }
        if (a.below != null && now != null && now <= a.below && (was == null || was > a.below)) why.add(Why.BELOW)
        val sale = after.links.firstOrNull { l -> l.onSale && old(l)?.let { it.price != null && !it.onSale } == true }
        if (a.sale && sale != null) why.add(Why.SALE)
        val low = before.lowestEver()
        if (a.lowest && now != null && low != null && now < low - 0.004) why.add(Why.LOWEST)
        val back = after.links.firstOrNull { l -> l.inStock == true && old(l)?.inStock == false }
        if (a.stock && back != null) why.add(Why.STOCK)
        val moved = after.links.firstOrNull { l -> l.price != null && old(l)?.price != null && Math.abs(l.price - old(l)!!.price!!) > 0.004 }
        if (a.any && moved != null) why.add(if (moved.price!! < old(moved)!!.price!!) Why.DOWN else Why.UP)
        if (why.isNotEmpty()) {
            val link = when (why.first()) {
                Why.BELOW, Why.LOWEST -> best
                Why.SALE -> sale
                Why.STOCK -> back
                else -> moved
            }
            return Told(after, why, link, link?.let { old(it)?.price })
        }
        // can't be read three checks in a row: said once
        val stuck = after.links.firstOrNull { l -> l.fails == 3 && old(l)?.fails == 2 }
        return if (problems && stuck != null) Told(after, listOf(Why.UNREADABLE), stuck, null) else null
    }
}
