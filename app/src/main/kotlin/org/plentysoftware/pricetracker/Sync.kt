package org.plentysoftware.pricetracker

import android.content.Context
import android.content.SharedPreferences
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import org.json.JSONObject
import org.plentysoftware.connect.Connect
import org.plentysoftware.connect.ConnectClient
import org.plentysoftware.connect.ConnectPull
import org.plentysoftware.connect.ConnectSync
import org.plentysoftware.settings.PlentySettingsFile
import org.plentysoftware.sync.PlentySync
import org.plentysoftware.sync.PlentySyncSource
import java.io.File
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Price Tracker on Plenty Connect: what you watch, the archive, each price history and your settings, yours alone, kept
 * the same on your phones. The server only keeps them: it never looks up a product or a price (each phone does that).
 *
 * In the server's "pricetracker" collection, always private:
 *   "<your person id>.t-<thing id>"   {"kind": "thing", ...} ([Thing.data])
 *   "<your person id>.settings"       {"kind": "settings", "changed": ..., "settings": the settings file}
 *
 * Named by you, not by the phone, so a new phone (or a reinstall) has them straight away. The last change wins. A server
 * that doesn't know the collection yet is told about plainly, and nothing is sent (its hello says what it has; never a
 * version number).
 */
object TrackerSync {
    const val COLL = "pricetracker"
    const val KIND = "things"
    const val KIND_SETTINGS = "settings"
    private const val PULL = "pricetracker-v1"
    private const val GAP = 30_000L
    private val running = AtomicBoolean(false)
    private val again = AtomicBoolean(false)
    private val json = Json { ignoreUnknownKeys = true }

    /** Set while settings from another phone are put in, so they aren't counted as a change made here. */
    @Volatile private var applying = false
    @Volatile private var appContext: Context? = null

    private fun state(c: Context) = c.applicationContext.getSharedPreferences("tracker_sync", Context.MODE_PRIVATE)

    /** Something changed here: to Plenty Connect and your other phones shortly. */
    fun soon(c: Context) {
        ConnectSync.soon(c)
        PlentySync.soon(c)
    }

    // ------------------------------------------------------------------------------------------------ settings

    private val listener = SharedPreferences.OnSharedPreferenceChangeListener { _, key ->
        if (key != null && (PlentySettingsFile.isThisPhoneOnly(key) || PlentySettingsFile.isSecret(key))) return@OnSharedPreferenceChangeListener
        appContext?.let(::settingsChanged)
    }

    /** Watches the settings for changes (from the app's start). */
    fun watch(c: Context) {
        appContext = c.applicationContext
        listOf(TrackerPrefs.FILE, "Prefs").forEach { c.getSharedPreferences(it, Context.MODE_PRIVATE).registerOnSharedPreferenceChangeListener(listener) }
        if (state(c).getString("settings_sig", null) == null) state(c).edit().putString("settings_sig", sig(c)).apply()
    }

    private fun settingsChanged(c: Context) {
        if (applying) return
        val sig = sig(c)
        if (sig == state(c).getString("settings_sig", null)) return
        state(c).edit().putString("settings_sig", sig).putLong("settings_changed", System.currentTimeMillis()).apply()
        soon(c)
    }

    /** The settings people choose: Price Tracker's own and the shared look, not counters that change by themselves. */
    private fun settings(c: Context): JSONObject {
        val all = PlentySettingsFile.toJson(c)
        all.optJSONObject(PlentySettingsFile.MAIN_FILE)?.let { main ->
            val keep = JSONObject()
            main.keys().forEach { k -> if (k in org.plentysoftware.settings.PlentySettingsRules.SHARED_KINDS || k.startsWith("plenty_")) keep.put(k, main.get(k)) }
            all.put(PlentySettingsFile.MAIN_FILE, keep)
        }
        return all
    }

    private fun sig(c: Context) = settings(c).toString().hashCode().toString(16)

    fun settingsData(c: Context): JSONObject = JSONObject().put("kind", KIND_SETTINGS).put("changed", state(c).getLong("settings_changed", 0)).put("settings", settings(c))

    fun takeSettings(c: Context, data: JSONObject) {
        applying = true
        try {
            data.optJSONObject("settings")?.let { PlentySettingsFile.fromJson(c, it) }
        } catch (_: Exception) {
        } finally {
            applying = false
        }
        state(c).edit().putLong("settings_changed", data.optLong("changed")).putString("settings_sig", sig(c)).apply()
        Checks.schedule(c, again = true)
    }

    // ------------------------------------------------------------------------------------------------ syncing

    fun maybeSync(c: Context, force: Boolean = false, done: ((String?) -> Unit)? = null) {
        val app = c.applicationContext
        val client = Connect.client(app)
        if (!client.isJoined || (!force && System.currentTimeMillis() - Connect.lastSync(app) < GAP)) {
            done?.invoke(null)
            return
        }
        if (!running.compareAndSet(false, true)) {
            if (force) again.set(true)
            done?.invoke(null)
            return
        }
        Thread {
            val problem = try {
                run(app, client).also { Connect.setLastSync(app, System.currentTimeMillis()) }
            } catch (e: Exception) {
                e.message ?: app.getString(R.string.pt_went_wrong)
            } finally {
                running.set(false)
            }
            Connect.setLastProblem(app, problem)
            done?.invoke(problem)
            if (again.getAndSet(false) && problem == null) maybeSync(app, force = true)
        }.start()
    }

    /** Whether the server keeps Price Tracker's things (its hello lists the collection or the feature). */
    fun serverHas(hello: JsonObject): Boolean = listOf("features", "collections").any { key ->
        (hello[key] as? JsonArray)?.any { (it as? JsonPrimitive)?.contentOrNull == COLL } == true
    }

    private fun thingId(me: String, t: String) = "$me.t-$t"

    private fun run(c: Context, client: ConnectClient): String? {
        if (!serverHas(client.hello())) return c.getString(R.string.pt_sync_needs_server)
        val me = client.personId ?: return null
        val store = ThingStore.get(c)
        val st = state(c)
        val things = Connect.sends(c, KIND)
        val settings = Connect.sends(c, KIND_SETTINGS)
        val pending = gone(c)

        // what changed on your other phones
        ConnectPull(c, client, PULL).pull(listOf(COLL)) { changes ->
            for (ch in changes) {
                if (ch.owner != me) continue
                val data = if (ch.deleted) null else ch.data?.let { JSONObject(it.toString()) }
                if (ch.id == "$me.settings") {
                    st.edit().putLong("rev_settings", ch.rev).apply()
                    // newer than this phone's, or this phone has chosen nothing yet (a new phone)
                    if (settings && data != null && data.optLong("changed") > st.getLong("settings_changed", 0)) {
                        takeSettings(c, data)
                        st.edit().putLong("settings_sent", data.optLong("changed")).apply()
                    }
                    continue
                }
                if (!things || !ch.id.startsWith("$me.t-")) continue
                val id = ch.id.removePrefix("$me.t-")
                val here = store.get(id)
                when {
                    data == null -> if (here != null && !here.dirty) store.forget(id)
                    // deleted here and not told the server yet: it goes there next
                    id in pending -> {}
                    here != null && here.rev >= ch.rev -> {}
                    here == null -> store.save(Thing.fromJson(data).copy(id = id, rev = ch.rev, dirty = false), touch = false)
                    else -> {
                        val theirs = Thing.fromJson(data).copy(rev = ch.rev)
                        // both changed: the newer one wins, with both phones' prices kept
                        store.update(id, touch = false) { mine ->
                            if (mine.dirty && mine.updated > theirs.updated)
                                mine.copy(rev = ch.rev, links = mine.links.map { l -> theirs.links.firstOrNull { it.id == l.id }?.let { l.copy(history = Link.merge(l.history, it.history)) } ?: l })
                            else mine.takeIn(theirs).copy(dirty = false)
                        }
                    }
                }
            }
        }

        // what changed here
        var refused: String? = null
        fun why(r: JsonObject, id: String) = org.plentysoftware.connect.ConnectProblem.of(r, id, COLL, "")?.message?.takeIf { it.isNotBlank() } ?: c.getString(R.string.pt_sync_refused)
        if (things) {
            if (pending.isNotEmpty()) {
                send(client, pending.map { id -> buildJsonObject { put("c", COLL); put("id", thingId(me, id)); put("base", 0); put("deleted", true) } })
                told(c, pending)
            }
            for (batch in store.all().filter { it.dirty || it.rev == 0L }.chunked(100)) {
                val results = send(client, batch.map { t ->
                    buildJsonObject {
                        put("c", COLL); put("id", thingId(me, t.id)); put("base", t.rev); put("share", "private"); put("deleted", false)
                        put("data", json.parseToJsonElement(t.data().toString()))
                    }
                })
                batch.forEachIndexed { i, t ->
                    val r = results.getOrNull(i) ?: return@forEachIndexed
                    if (r["ok"]?.jsonPrimitive?.booleanOrNull == true) {
                        val rev = r["rev"]?.jsonPrimitive?.longOrNull ?: 0
                        // changed again while it was going: it goes again next time
                        store.update(t.id, touch = false) { now -> now.copy(rev = rev, dirty = now.updated != t.updated) }
                    } else if (refused == null) refused = c.getString(R.string.pt_sync_named, t.name, why(r, t.id))
                }
            }
        }
        val changed = st.getLong("settings_changed", 0)
        if (settings && changed > st.getLong("settings_sent", 0)) {
            val r = send(client, listOf(buildJsonObject {
                put("c", COLL); put("id", "$me.settings"); put("base", st.getLong("rev_settings", 0)); put("share", "private"); put("deleted", false)
                put("data", json.parseToJsonElement(settingsData(c).toString()))
            })).firstOrNull()
            if (r?.get("ok")?.jsonPrimitive?.booleanOrNull == true) st.edit().putLong("settings_sent", changed).putLong("rev_settings", r["rev"]?.jsonPrimitive?.longOrNull ?: 0).apply()
            else if (r != null && refused == null) refused = why(r, "settings")
        }
        return refused
    }

    private fun send(client: ConnectClient, changes: List<JsonObject>): List<JsonObject> {
        val answer = client.call("POST", "/api/v1/sync", buildJsonObject {
            put("lastWins", true)
            put("changes", JsonArray(changes))
        }).jsonObject
        return (answer["results"] as? JsonArray).orEmpty().map { it.jsonObject }
    }

    /** After leaving the server: everything stays on this phone, and would go up afresh to another server. */
    fun forget(c: Context) {
        val store = ThingStore.get(c)
        store.all().forEach { t -> store.update(t.id, touch = false) { it.copy(rev = 0, dirty = true) } }
        state(c).edit().remove("rev_settings").remove("settings_sent").apply()
        told(c, gone(c))
        ConnectPull(c, Connect.client(c), PULL).reset()
    }

    // ------------------------------------------------------------------------------------------------ deletes

    private fun file(c: Context) = File(c.filesDir, "deleted_things.txt")
    private fun gone(c: Context): Set<String> = synchronized(this) { file(c).let { if (it.exists()) it.readLines().filter { l -> l.isNotBlank() }.toSet() else emptySet() } }

    private fun told(c: Context, ids: Set<String>) = synchronized(this) {
        val left = gone(c) - ids
        if (left.isEmpty()) file(c).delete() else file(c).writeText(left.joinToString("\n", postfix = "\n"))
    }

    /** Deleted here: off the server at the next sync, if it's there. */
    fun deleted(c: Context, t: Thing) {
        if (t.rev > 0) synchronized(this) { file(c).appendText(t.id + "\n") }
        soon(c)
    }
}

/** Other ways to sync: your other phone (paired by QR code, over Wi-Fi) or a folder. The same things and settings. */
object TrackerPhoneSync : PlentySyncSource {
    override val collections = listOf(TrackerSync.COLL)
    override val refs: Set<String> = emptySet()
    private const val SETTINGS = "settings"
    private val json = Json { ignoreUnknownKeys = true }

    private fun parse(o: JSONObject) = json.parseToJsonElement(o.toString()).jsonObject

    override fun records(context: Context, collection: String): Map<String, JsonObject> {
        if (collection != TrackerSync.COLL) return emptyMap()
        return ThingStore.get(context).all().associate { it.id to parse(it.data()) } + (SETTINGS to parse(TrackerSync.settingsData(context)))
    }

    override fun sharedIdOf(context: Context, collection: String, localId: String, data: JsonObject): String = localId

    override fun write(context: Context, collection: String, localId: String?, data: JsonObject): String? {
        if (collection != TrackerSync.COLL) return null
        val o = JSONObject(data.toString())
        if (o.optString("kind") == TrackerSync.KIND_SETTINGS) {
            TrackerSync.takeSettings(context, o)
            return SETTINGS
        }
        val theirs = Thing.fromJson(o)
        val store = ThingStore.get(context)
        val id = localId ?: theirs.id
        val here = store.get(id)
        // it goes to Plenty Connect from here too, if this phone's joined
        store.save((here?.takeIn(theirs) ?: theirs.copy(id = id)).copy(rev = here?.rev ?: 0, dirty = true), touch = false)
        ConnectSync.soon(context)
        return id
    }

    override fun delete(context: Context, collection: String, localId: String) {
        if (localId != SETTINGS) ThingStore.get(context).delete(localId)
    }
}
