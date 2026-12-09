package org.plentysoftware.pricetracker

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import org.plentysoftware.bin.PlentyBin
import java.io.File

/** Everything being watched (and the archive), in one JSON file in the app's private storage, with its pictures beside it. */
class ThingStore private constructor(private val context: Context) {
    private val file = File(context.filesDir, "things.json")
    private val pictures = File(context.filesDir, "pictures").apply { mkdirs() }
    private var cache: List<Thing>? = null
    private val listeners = ArrayList<() -> Unit>()

    companion object {
        const val BIN_KIND = "thing"
        @android.annotation.SuppressLint("StaticFieldLeak") // the application's context only
        @Volatile private var one: ThingStore? = null
        fun get(c: Context): ThingStore = one ?: synchronized(this) { one ?: ThingStore(c.applicationContext).also { one = it } }
    }

    fun onChange(l: () -> Unit) = synchronized(listeners) { listeners.add(l) }
    fun offChange(l: () -> Unit) = synchronized(listeners) { listeners.remove(l) }
    private fun changed() = synchronized(listeners) { listeners.toList() }.forEach { it() }

    @Synchronized
    fun all(): List<Thing> = cache ?: try {
        if (file.exists()) JSONArray(file.readText()).objects().map(Thing::fromJson) else emptyList()
    } catch (_: Exception) {
        // a damaged file is kept aside, never written over
        file.copyTo(File(context.filesDir, "things.damaged.${System.currentTimeMillis()}.json"), overwrite = true)
        emptyList()
    }.also { cache = it }

    fun get(id: String): Thing? = all().firstOrNull { it.id == id }

    @Synchronized
    private fun write(list: List<Thing>) {
        val tmp = File(file.parentFile, file.name + ".tmp")
        tmp.writeText(JSONArray(list.map { it.toJson() }).toString())
        if (!tmp.renameTo(file)) {
            file.delete()
            tmp.renameTo(file)
        }
        cache = list
    }

    /** Saves it. [touch]: a change to send to Plenty Connect and your other phones (a check that found nothing new isn't). */
    fun save(t: Thing, touch: Boolean = true) {
        synchronized(this) {
            val out = if (touch) t.copy(updated = System.currentTimeMillis(), dirty = true) else t
            val list = all()
            write(if (list.any { it.id == t.id }) list.map { if (it.id == t.id) out else it } else list + out)
        }
        changed()
        if (touch) TrackerSync.soon(context)
    }

    /** Changes the one that's there now (so a check and a person's edit can't undo each other). */
    fun update(id: String, touch: Boolean = true, change: (Thing) -> Thing): Thing? {
        val out = synchronized(this) {
            val now = get(id) ?: return null
            val next = change(now)
            if (next == now) return now
            val saved = if (touch) next.copy(updated = System.currentTimeMillis(), dirty = true) else next
            write(all().map { if (it.id == id) saved else it })
            saved
        }
        changed()
        if (touch) TrackerSync.soon(context)
        return out
    }

    /** Takes it off this phone without the bin (it was deleted on another of your phones). */
    fun forget(id: String) {
        synchronized(this) { write(all().filter { it.id != id }) }
        File(pictures, id).delete()
        changed()
    }

    /** Deletes it: into the recycle bin for 30 days, and off Plenty Connect and your other phones. */
    fun delete(id: String) {
        val t = get(id) ?: return
        PlentyBin.put(context, BIN_KIND, t.name, t.links.joinToString(", ") { it.shop }, t.toJson().toString())
        TrackerSync.deleted(context, t)
        forget(id)
    }

    /** Back from the bin, as a new one (the old one's been deleted everywhere). */
    fun restore(data: String): Boolean = try {
        save(Thing.fromJson(JSONObject(data)).copy(id = newId(), rev = 0))
        true
    } catch (_: Exception) {
        false
    }

    fun pictureOf(t: Thing): File? = File(pictures, t.id).takeIf { it.exists() }

    /** Fetches its picture from the shop, if there is one and it isn't here. Background thread. */
    fun fetchPicture(t: Thing) {
        if (t.image.isEmpty() || pictureOf(t) != null) return
        val b = Reader.picture(t.image) ?: return
        File(pictures, t.id).writeBytes(b)
        changed()
    }
}

/** Price Tracker's own settings (they go in settings files, Move to a new phone and Plenty Connect). */
class TrackerPrefs(c: Context) {
    private val p = c.getSharedPreferences(FILE, Context.MODE_PRIVATE)

    companion object {
        const val FILE = "tracker_prefs"
        val SORTS = listOf("state", "name", "price", "added")
        val DEFAULTS: Map<String, Any> = mapOf(
            "sort" to "state", "every_hours" to 24, "check_hour" to 7, "wifi_only" to false,
            "new_sale" to true, "new_any" to true, "new_lowest" to true, "new_stock" to false,
            "together" to false, "quiet" to true, "quiet_from" to 21, "quiet_to" to 7, "say_unreadable" to true,
        )
    }

    private fun bool(k: String) = p.getBoolean(k, DEFAULTS[k] as Boolean)
    private fun int(k: String) = p.getInt(k, DEFAULTS[k] as Int)
    private fun put(k: String, v: Boolean) = p.edit().putBoolean(k, v).apply()
    private fun put(k: String, v: Int) = p.edit().putInt(k, v).apply()

    var sort: String
        get() = p.getString("sort", "state")?.takeIf { it in SORTS } ?: "state"
        set(v) = p.edit().putString("sort", v).apply()
    /** Hours between checks: 12, 24, 168 (a week), or 0 for only when asked. */
    var everyHours: Int
        get() = int("every_hours").takeIf { it in listOf(0, 12, 24, 168) } ?: 24
        set(v) = put("every_hours", v)
    var checkHour: Int
        get() = int("check_hour").coerceIn(0, 23)
        set(v) = put("check_hour", v)
    var wifiOnly: Boolean
        get() = bool("wifi_only")
        set(v) = put("wifi_only", v)
    var newSale: Boolean
        get() = bool("new_sale")
        set(v) = put("new_sale", v)
    var newAny: Boolean
        get() = bool("new_any")
        set(v) = put("new_any", v)
    var newLowest: Boolean
        get() = bool("new_lowest")
        set(v) = put("new_lowest", v)
    var newStock: Boolean
        get() = bool("new_stock")
        set(v) = put("new_stock", v)
    /** One notification for everything a check found, instead of one each. */
    var together: Boolean
        get() = bool("together")
        set(v) = put("together", v)
    var quiet: Boolean
        get() = bool("quiet")
        set(v) = put("quiet", v)
    var quietFrom: Int
        get() = int("quiet_from").coerceIn(0, 23)
        set(v) = put("quiet_from", v)
    var quietTo: Int
        get() = int("quiet_to").coerceIn(0, 23)
        set(v) = put("quiet_to", v)
    var sayUnreadable: Boolean
        get() = bool("say_unreadable")
        set(v) = put("say_unreadable", v)

    fun newAlerts() = Alerts(below = null, sale = newSale, any = newAny, lowest = newLowest, stock = newStock)

    fun isQuiet(hour: Int) = quiet && isQuiet(hour, quietFrom, quietTo)
}

/** Whether [hour] is between [from] and [to], over midnight or not. */
fun isQuiet(hour: Int, from: Int, to: Int) = if (from == to) false else if (from < to) hour in from until to else hour >= from || hour < to
