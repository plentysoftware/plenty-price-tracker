package org.plentysoftware.pricetracker

import org.fossify.commons.activities.BaseSimpleActivity
import org.plentysoftware.bin.PlentyBin
import org.plentysoftware.settings.PlentyPermissions
import org.plentysoftware.settings.PlentySettingsFile
import org.plentysoftware.settings.PlentySettingsRules
import java.util.concurrent.Executors

/** Plenty Price Tracker's application (Fossify's, which sets up the shared code). */
class TrackerApp : org.fossify.commons.FossifyApp() {
    override fun onCreate() {
        super.onCreate()
        org.plentysoftware.share.PlentyData.app = TrackerData
        PlentySettingsFile.addFile(TrackerPrefs.FILE, TrackerPrefs.DEFAULTS)
        PlentySettingsRules.appTextRules = mapOf("sort" to { v: String -> v in TrackerPrefs.SORTS })
        PlentyPermissions.why = mapOf(PlentyPermissions.NOTIFICATIONS to getString(R.string.pt_perm_notifications))
        PlentyBin.restorers[ThingStore.BIN_KIND] = { c, e -> ThingStore.get(c).restore(e.data) }
        org.plentysoftware.connect.ConnectSync.register(this) { c, force, done -> TrackerSync.maybeSync(c, force, done) }
        org.plentysoftware.connect.Connect.onLeft = { c -> TrackerSync.forget(c) }
        org.plentysoftware.welcome.PlentyWelcome.connectKinds = listOf(TrackerSync.KIND to getString(R.string.pt_kind_things), TrackerSync.KIND_SETTINGS to getString(R.string.pt_kind_settings))
        org.plentysoftware.welcome.PlentyWelcome.privacyNote = getString(R.string.pt_privacy_title) to getString(R.string.pt_privacy)
        org.plentysoftware.sync.PlentySync.register(this, TrackerPhoneSync)
        TrackerSync.watch(this)
        Notify.channels(this)
        Checks.schedule(this)
    }
}

/** Every Price Tracker screen: Fossify's base screen with Price Tracker's name and icon. */
abstract class TrackerActivity : BaseSimpleActivity() {
    protected val work = Executors.newSingleThreadExecutor()
    protected val store by lazy { ThingStore.get(this) }
    protected val prefs by lazy { TrackerPrefs(this) }

    override fun getAppIconIDs() = arrayListOf(R.mipmap.ic_launcher)
    override fun getAppLauncherName() = getString(R.string.app_launcher_name)
    override fun getRepositoryName() = null

    override fun onDestroy() {
        super.onDestroy()
        work.shutdown()
    }

    /** Runs [job] away from the screen, then [then] with its answer (or the problem in words) back on it. */
    protected fun <T> background(job: () -> T, then: (T?, String?) -> Unit) {
        work.execute {
            var out: T? = null
            var problem: String? = null
            try {
                out = job()
            } catch (e: Exception) {
                problem = e.message ?: getString(R.string.pt_went_wrong)
            }
            runOnUiThread { if (!isFinishing && !isDestroyed) then(out, problem) }
        }
    }

    /** Opens a shop's page in the person's own browser. */
    fun openShop(url: String) = org.plentysoftware.settings.SharedPages.openLink(this, url)
}
