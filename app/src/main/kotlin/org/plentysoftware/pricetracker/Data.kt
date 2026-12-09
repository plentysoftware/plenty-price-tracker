package org.plentysoftware.pricetracker

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import androidx.documentfile.provider.DocumentFile
import org.json.JSONArray
import org.json.JSONObject
import org.plentysoftware.share.PlentyDataSource
import org.plentysoftware.share.PlentyExport
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.atomic.AtomicBoolean

/** Settings > Your data, and Move to a new phone: everything being watched and the archive, with its price history, as JSON. */
object TrackerData : PlentyDataSource {
    override val appName = "Plenty Price Tracker"
    override val kind = "prices"
    const val SEND_PREFIX = "PLENTYPRICE1:"

    fun stamp(): String = SimpleDateFormat("yyyy-MM-dd-HHmm", Locale.US).format(Date())

    fun json(c: Context): String = JSONObject().put("app", "pricetracker").put("version", 1)
        .put("things", JSONArray(ThingStore.get(c).all().map { it.data() })).toString(1)

    override fun export(context: Context) = PlentyExport("plenty-price-tracker-${stamp()}.json", "application/json", json(context).toByteArray())

    override fun import(context: Context, bytes: ByteArray, name: String?): String = read(context, String(bytes, Charsets.UTF_8))

    override fun partLine(context: Context, part: String): String = ThingStore.get(context).all().size.let { context.resources.getQuantityString(R.plurals.pt_things, it, it) }

    /** Adds what's in a backup. One already here (the same thing) gets the backup's price history; nothing is written over. */
    fun read(c: Context, text: String): String {
        val things = parse(text) ?: throw IllegalArgumentException(c.getString(R.string.pt_not_backup))
        val store = ThingStore.get(c)
        var added = 0
        for (t in things) {
            if (t.name.isBlank() && t.links.isEmpty()) continue
            val here = store.get(t.id)
            if (here == null) {
                store.save(t.copy(rev = 0))
                added++
            } else store.update(t.id) { now ->
                now.copy(links = now.links.map { l -> t.links.firstOrNull { it.id == l.id }?.let { l.copy(history = Link.merge(l.history, it.history)) } ?: l })
            }
        }
        return c.resources.getQuantityString(R.plurals.pt_added, added, added)
    }

    fun parse(text: String): List<Thing>? = try {
        val o = JSONObject(text)
        if (o.optString("app") != "pricetracker") null else o.optJSONArray("things").objects().take(5000).map(Thing::fromJson)
    } catch (_: Exception) {
        null
    }

    /** One thing for another phone (a QR code): its name and links, not its history or your alerts. */
    fun sendText(t: Thing): String = SEND_PREFIX + JSONObject().put("name", t.name).put("links", JSONArray(t.links.map { JSONObject().put("url", it.url).put("shop", it.shop) })).toString()

    fun fromSent(text: String): Thing? = try {
        val o = JSONObject(text.trim().removePrefix(SEND_PREFIX))
        val links = o.optJSONArray("links").objects().take(Thing.MAX_LINKS).mapNotNull(Link::fromJson).map { Link(url = it.url, shop = it.shop) }
        Thing(name = o.optString("name").take(200), links = links).takeIf { it.name.isNotBlank() && links.isNotEmpty() }
    } catch (_: Exception) {
        null
    }

    override fun importText(context: Context, text: String): String? {
        if (!text.trim().startsWith(SEND_PREFIX)) return null
        val t = fromSent(text) ?: return null
        ThingStore.get(context).save(t.copy(alerts = TrackerPrefs(context).newAlerts()))
        return context.resources.getQuantityString(R.plurals.pt_added, 1, 1)
    }

    /** Every price kept, as a spreadsheet: one row for each change. */
    fun csv(things: List<Thing>): String {
        // a cell starting with = + - or @ would be run as a formula by a spreadsheet
        fun cell(s: String): String = (if (s.firstOrNull() in listOf('=', '+', '-', '@')) "'$s" else s).let { if (it.any { ch -> ch in ",\"\n\r" }) "\"" + it.replace("\"", "\"\"") + "\"" else it }
        val day = SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.US)
        val rows = things.flatMap { t -> t.links.flatMap { l -> l.history.map { p -> listOf(t.name, l.shop, day.format(Date(p.at)), String.format(Locale.US, "%.2f", p.price), l.currency, l.url).joinToString(",") { cell(it) } } } }
        return (listOf("Thing,Shop,Date,Price,Currency,Link") + rows).joinToString("\r\n", postfix = "\r\n")
    }
}

/** Backups: a file a day into a folder you pick (a cloud's folder too), locked when there's a password. */
object TrackerBackup {
    private const val KEEP = 10
    private const val FILE = "tracker_backup"
    private val running = AtomicBoolean(false)
    private fun prefs(c: Context) = c.getSharedPreferences(FILE, Context.MODE_PRIVATE)

    fun folder(c: Context): Uri? = prefs(c).getString("folder", null)?.let(Uri::parse)
    fun folderName(c: Context) = folder(c)?.let { DocumentFile.fromTreeUri(c, it)?.name }
    fun setFolder(c: Context, uri: Uri) {
        try {
            c.contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
        } catch (_: Exception) {
        }
        prefs(c).edit().putString("folder", uri.toString()).apply()
    }

    fun daily(c: Context) = prefs(c).getBoolean("daily", false)
    fun setDaily(c: Context, on: Boolean) = prefs(c).edit().putBoolean("daily", on).apply()
    fun last(c: Context) = prefs(c).getLong("last", 0)
    fun lastProblem(c: Context): String? = prefs(c).getString("problem", null)

    fun maybeDaily(c: Context) {
        if (daily(c) && folder(c) != null && System.currentTimeMillis() - last(c) > 20 * 3600_000L) backUp(c)
    }

    /** Makes one now. Returns a problem in words, or null. Background thread. */
    fun backUp(c: Context): String? {
        if (!running.compareAndSet(false, true)) return null
        val problem = try {
            val tree = folder(c) ?: throw IllegalStateException(c.getString(R.string.pt_b_nowhere))
            val name = "plenty-price-tracker-${TrackerData.stamp()}.json"
            val (bytes, named) = org.plentysoftware.share.PlentyBackupLock.apply(c, TrackerData.json(c).toByteArray(), name)
            val gone = c.getString(R.string.pt_b_gone)
            val dir = DocumentFile.fromTreeUri(c, tree) ?: throw IllegalStateException(gone)
            val f = dir.createFile(if (named != name) "application/octet-stream" else "application/json", named) ?: throw IllegalStateException(gone)
            c.contentResolver.openOutputStream(f.uri)?.use { it.write(bytes) } ?: throw IllegalStateException(gone)
            dir.listFiles().filter { it.name?.startsWith("plenty-price-tracker-") == true }.sortedByDescending { it.name }.drop(KEEP).forEach {
                try {
                    DocumentsContract.deleteDocument(c.contentResolver, it.uri)
                } catch (_: Exception) {
                }
            }
            null
        } catch (e: Exception) {
            e.message ?: c.getString(R.string.pt_went_wrong)
        } finally {
            running.set(false)
        }
        prefs(c).edit().putString("problem", problem).apply { if (problem == null) putLong("last", System.currentTimeMillis()) }.apply()
        return problem
    }

    fun restore(c: Context, uri: Uri): String = TrackerData.read(c, org.plentysoftware.share.PlentyProtect.openInput(c, uri).use { it.readBytes().toString(Charsets.UTF_8) })
}
