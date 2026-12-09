package org.plentysoftware.pricetracker

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import java.time.LocalDateTime
import java.time.temporal.ChronoUnit
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

/** Checks every shop's price: once a day by itself (or as often as you pick), and when you ask. */
object Checks {
    private const val WORK = "price-checks"
    private const val MORE = "price-checks-more"
    private val running = AtomicBoolean(false)

    private fun state(c: Context) = c.getSharedPreferences("tracker_checks", Context.MODE_PRIVATE)
    fun last(c: Context) = state(c).getLong("last", 0)
    val isRunning get() = running.get()

    /** Sets the daily check. [again]: the settings changed, so it starts over from the new time. */
    fun schedule(c: Context, again: Boolean = false) {
        val prefs = TrackerPrefs(c)
        val wm = try {
            WorkManager.getInstance(c)
        } catch (_: Exception) {
            return
        }
        if (prefs.everyHours == 0) {
            wm.cancelUniqueWork(WORK)
            return
        }
        val now = LocalDateTime.now()
        var next = now.toLocalDate().atTime(prefs.checkHour, 2)
        val step = if (prefs.everyHours == 12) 12L else 24L
        while (!next.isAfter(now)) next = next.plusHours(step)
        val req = PeriodicWorkRequestBuilder<CheckWorker>(prefs.everyHours.toLong(), TimeUnit.HOURS)
            .setInitialDelay(ChronoUnit.MINUTES.between(now, next).coerceAtLeast(1), TimeUnit.MINUTES)
            .setConstraints(net(prefs)).build()
        try {
            wm.enqueueUniquePeriodicWork(WORK, if (again) ExistingPeriodicWorkPolicy.CANCEL_AND_REENQUEUE else ExistingPeriodicWorkPolicy.KEEP, req)
        } catch (_: Exception) {
        }
    }

    private fun net(prefs: TrackerPrefs) = Constraints.Builder().setRequiredNetworkType(if (prefs.wifiOnly) NetworkType.UNMETERED else NetworkType.CONNECTED).build()

    /** Carries on soon with what there wasn't time for (Android gives a background job ten minutes). */
    fun more(c: Context) {
        try {
            WorkManager.getInstance(c).enqueueUniqueWork(MORE, ExistingWorkPolicy.REPLACE,
                OneTimeWorkRequestBuilder<CheckWorker>().setInitialDelay(15, TimeUnit.MINUTES).setConstraints(net(TrackerPrefs(c))).build())
        } catch (_: Exception) {
        }
    }

    private fun onWifi(c: Context): Boolean = try {
        !c.getSystemService(android.net.ConnectivityManager::class.java).isActiveNetworkMetered
    } catch (_: Exception) {
        true
    }

    /** When the app opens: catches up, if Android held the last check back. */
    fun catchUp(c: Context) {
        val prefs = TrackerPrefs(c)
        if (prefs.everyHours == 0 || (prefs.wifiOnly && !onWifi(c))) return
        val app = c.applicationContext
        if (System.currentTimeMillis() - last(app) > (prefs.everyHours + 2) * 3600_000L && due(app, force = false).isNotEmpty())
            Thread { run(app, force = false, notify = true, budgetMs = 8 * 60_000L) }.start()
    }

    /** The links to check, the ones waiting longest first. Not forced: only ones not looked at in the last half period. */
    private fun due(c: Context, force: Boolean, only: String? = null): List<Pair<String, Link>> {
        val half = maxOf(TrackerPrefs(c).everyHours, 12) * 1800_000L
        val now = System.currentTimeMillis()
        return ThingStore.get(c).all().filter { if (only != null) it.id == only else it.watching }
            .flatMap { t -> t.links.filter { !it.manual && (force || now - it.checked > half) }.map { t.id to it } }.sortedBy { it.second.checked }
    }

    /**
     * Checks prices, and says what's changed. Returns false if it ran out of time (the rest are still due) or another
     * check was going. Background thread.
     */
    fun run(c: Context, force: Boolean, notify: Boolean, only: String? = null, budgetMs: Long = 30 * 60_000L, stopped: () -> Boolean = { false }, progress: ((Int, Int) -> Unit)? = null): Boolean {
        if (!running.compareAndSet(false, true)) return false
        try {
            val store = ThingStore.get(c)
            val start = System.currentTimeMillis()
            val todo = due(c, force, only)
            val ids = todo.map { it.first }.distinct()
            val before = ids.mapNotNull { store.get(it) }.associateBy { it.id }
            var finished = true
            for ((n, pair) in todo.withIndex()) {
                if (stopped() || System.currentTimeMillis() - start > budgetMs) {
                    finished = false
                    break
                }
                progress?.invoke(n, todo.size)
                val (id, link) = pair
                val r = Reader.read(c, link.url)
                take(store, id, link.id, r)
                if (r.problem == Problem.OFFLINE && n == 0) {
                    finished = false
                    break
                }
            }
            for (id in ids) store.get(id)?.let { store.fetchPicture(it) }
            if (only == null && finished) state(c).edit().putLong("last", System.currentTimeMillis()).apply()
            if (notify) {
                val say = TrackerPrefs(c).sayUnreadable
                Notify.say(c, before.values.mapNotNull { b -> store.get(b.id)?.let { Decide.about(b, it, say) } })
            }
            return finished
        } finally {
            running.set(false)
        }
    }

    /** Puts one check's result on its link. Only a real change is sent to your other phones. */
    fun take(store: ThingStore, thingId: String, linkId: String, r: Result) {
        val now = System.currentTimeMillis()
        fun next(t: Thing): Thing {
            val links = t.links.map { l -> if (l.id != linkId) l else if (r.reading != null) l.read(r.reading, now) else l.failed(r.problem ?: Problem.NO_PRICE, now) }
            return t.copy(links = links, image = t.image.ifEmpty { r.reading?.image.orEmpty() })
        }
        val t = store.get(thingId) ?: return
        val old = t.links.firstOrNull { it.id == linkId } ?: return
        val new = next(t).links.first { it.id == linkId }
        store.update(thingId, touch = old.price != new.price || old.was != new.was || old.inStock != new.inStock) { next(it) }
    }
}

class CheckWorker(c: Context, params: WorkerParameters) : Worker(c, params) {
    override fun doWork(): androidx.work.ListenableWorker.Result {
        try {
            val done = Checks.run(applicationContext, force = false, notify = true, budgetMs = 8 * 60_000L, stopped = { isStopped })
            if (!done && !Checks.isRunning) Checks.more(applicationContext)
            TrackerBackup.maybeDaily(applicationContext)
        } catch (_: Exception) {
        }
        return androidx.work.ListenableWorker.Result.success()
    }
}

/** Notifications: what a check found. In quiet time they come without a sound. */
object Notify {
    private const val PRICES = "prices"
    private const val QUIET = "prices_quiet"
    private const val PROBLEMS = "problems"

    fun channels(c: Context) {
        val nm = c.getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(PRICES, c.getString(R.string.pt_channel_prices), NotificationManager.IMPORTANCE_DEFAULT).apply { description = c.getString(R.string.pt_channel_prices_desc) })
        nm.createNotificationChannel(NotificationChannel(QUIET, c.getString(R.string.pt_channel_quiet), NotificationManager.IMPORTANCE_LOW).apply { description = c.getString(R.string.pt_channel_quiet_desc) })
        nm.createNotificationChannel(NotificationChannel(PROBLEMS, c.getString(R.string.pt_channel_problems), NotificationManager.IMPORTANCE_LOW).apply { description = c.getString(R.string.pt_channel_problems_desc) })
    }

    fun say(c: Context, list: List<Decide.Told>) {
        if (list.isEmpty()) return
        val nm = c.getSystemService(NotificationManager::class.java) ?: return
        if (!nm.areNotificationsEnabled()) return
        val prefs = TrackerPrefs(c)
        val channel = if (prefs.isQuiet(java.time.LocalTime.now().hour)) QUIET else PRICES
        if (list.size > 1 && (prefs.together || list.size > 4)) {
            val style = NotificationCompat.InboxStyle()
            list.take(7).forEach { style.addLine(Words.told(c, it).let { (a, b) -> "$a. $b" }) }
            show(c, nm, 1, build(c, channel, c.resources.getQuantityString(R.plurals.pt_changes, list.size, list.size), list.joinToString(", ") { it.thing.name }, Intent(c, MainActivity::class.java), 1).setStyle(style))
            return
        }
        for (d in list) {
            val (title, text) = Words.told(c, d)
            val id = d.thing.id.hashCode()
            val ch = if (d.why == listOf(Decide.Why.UNREADABLE)) PROBLEMS else channel
            show(c, nm, id, build(c, ch, title, text, Intent(c, ItemActivity::class.java).putExtra(ItemActivity.EXTRA_ID, d.thing.id), id).setStyle(NotificationCompat.BigTextStyle().bigText(text)))
        }
    }

    private fun build(c: Context, channel: String, title: String, text: String, open: Intent, code: Int) = NotificationCompat.Builder(c, channel)
        .setSmallIcon(R.drawable.pt_ic_tag).setContentTitle(title).setContentText(text).setAutoCancel(true)
        .setColor(0xFF0A6661.toInt())
        .setContentIntent(PendingIntent.getActivity(c, code, open.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))

    private fun show(c: Context, nm: NotificationManager, id: Int, b: NotificationCompat.Builder) {
        try {
            nm.notify(id, b.build())
        } catch (_: SecurityException) {
        }
    }
}
