package org.plentysoftware.pricetracker

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.view.Gravity
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.activity.result.contract.ActivityResultContracts
import org.fossify.commons.extensions.toast
import org.plentysoftware.settings.ConnectPage
import org.plentysoftware.settings.PlentySettingsScreen
import org.plentysoftware.settings.SettingsPage
import org.plentysoftware.settings.SettingsRow
import org.plentysoftware.settings.SettingsSection
import org.plentysoftware.settings.SharedPages
import org.plentysoftware.ui.PlentyBottomBar

/**
 * Price Tracker's settings: the same pages, names and order as every Plenty app (SharedPages.main). The main page is the
 * app's third tab, so it has the bottom bar too.
 */
class SettingsActivity : TrackerActivity() {
    private lateinit var screen: PlentySettingsScreen
    private var bar: PlentyBottomBar? = null

    private val pickFolder = registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri != null) {
            TrackerBackup.setFolder(this, uri)
            TrackerBackup.setDaily(this, true)
            screen.draw()
        }
    }
    private val pickRestore = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) org.plentysoftware.share.PlentyProtect.prepareImport(this, uri) {
            background({ TrackerBackup.restore(this, uri) }) { said, problem -> toast(problem ?: said.orEmpty()) }
        }
    }
    private val saveSheet = registerForActivityResult(ActivityResultContracts.CreateDocument("text/csv")) { uri ->
        if (uri != null) background({ contentResolver.openOutputStream(uri, "wt")!!.use { it.write(TrackerData.csv(store.all()).toByteArray()) } }) { _, problem -> toast(problem ?: s(R.string.pt_saved_file)) }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        screen = PlentySettingsScreen(this, ::page) { row -> if (SharedPages.changesLook(row, this)) recreate() }
        screen.onCreate()
        val id = intent.getStringExtra(PlentySettingsScreen.EXTRA_PAGE)
        if (id == null || id == PlentySettingsScreen.MAIN) {
            val b = PlentyBottomBar(this)
            b.setTabs(Tabs.list(this), Tabs.SETTINGS)
            b.onSelect = { tab ->
                startActivity(Intent(this, MainActivity::class.java).putExtra(Tabs.EXTRA, tab).addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_NO_ANIMATION))
                finish()
                @Suppress("DEPRECATION")
                overridePendingTransition(0, 0)
            }
            addContentView(b, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM))
            // the last rows clear of the bar: space at the end of the rows themselves (the shared screen already keeps the
            // scroll view's own space; two of them setting that would never agree, and the screen would never stop drawing)
            val rows = screen.binding.plentySettingsHolder
            val usual = rows.paddingBottom
            b.addOnLayoutChangeListener { _, _, top, _, bottom, _, _, _, _ ->
                val want = usual + (bottom - top)
                if (rows.paddingBottom != want) rows.post { rows.setPadding(rows.paddingLeft, rows.paddingTop, rows.paddingRight, want) }
            }
            bar = b
        }
    }

    override fun onResume() {
        super.onResume()
        screen.onResume()
        bar?.select(Tabs.SETTINGS)
    }

    private fun s(id: Int) = getString(id)

    private fun page(id: String): SettingsPage? = when (id) {
        PlentySettingsScreen.MAIN -> main()
        CHECKS -> checks()
        SHOPS -> shops()
        NOTIFY -> notifications()
        SharedPages.YOUR_DATA -> SharedPages.yourData(this, listOf(SettingsSection(s(R.string.pt_s_sheet_label), listOf(
            SettingsRow.Action(s(R.string.pt_s_sheet), s(R.string.pt_s_sheet_info), icon = org.fossify.commons.R.drawable.plenty_ic_data) { saveSheet.launch("plenty-price-tracker-${TrackerData.stamp()}.csv") },
        ))))
        SharedPages.BACKUPS -> SharedPages.backups(this, SharedPages.BACKUPS, listOf(SettingsSection(null, backupRows())))
        SharedPages.PRIVACY -> SharedPages.privacy(this, { screen.draw() }, listOf(SettingsSection(s(R.string.pt_s_leaves), listOf(SettingsRow.Note(s(R.string.pt_privacy_long))))))
        ConnectPage.ID -> ConnectPage.page(
            activity = this,
            kinds = listOf(TrackerSync.KIND to s(R.string.pt_kind_things), TrackerSync.KIND_SETTINGS to s(R.string.pt_kind_settings)),
            syncNow = {
                toast(org.fossify.commons.R.string.plenty_connect_syncing)
                TrackerSync.maybeSync(this, force = true) { problem ->
                    runOnUiThread {
                        toast(problem ?: s(org.fossify.commons.R.string.plenty_connect_sync_done))
                        if (!isDestroyed) screen.draw()
                    }
                }
            },
            redraw = { screen.draw() },
        )
        else -> SharedPages.shared(this, id) { screen.draw() }
    }

    private fun main(): SettingsPage {
        SharedPages.issuesUrl = "$REPO/issues"
        return SharedPages.main(
            context = this,
            icon = R.drawable.pt_ic_tag,
            description = s(R.string.pt_s_desc),
            appSections = listOf(SettingsSection(s(R.string.pt_s_tracking), listOf(
                SettingsRow.Page(s(R.string.pt_s_checks), R.drawable.pt_ic_clock, CHECKS),
                SettingsRow.Page(s(R.string.pt_s_shops), R.drawable.pt_ic_shop, SHOPS),
            ))),
            notificationsPage = NOTIFY,
            backupsPage = SharedPages.BACKUPS,
            helpUrl = "$REPO#help",
            about = SharedPages.AboutInfo(
                sourceUrl = REPO,
                whatsNewUrl = "$REPO/releases",
                credits = listOf(
                    s(R.string.pt_credit_restock) to "https://github.com/plentysoftware/Restock",
                    s(R.string.pt_credit_schema) to "https://schema.org/Product",
                    s(R.string.pt_credit_libraries) to "https://apps.plentysoftware.org/credits/",
                ),
            ),
        )
    }

    private fun hours() = (0..23).map { it to Words.hour(this, it) }

    private fun checks() = SettingsPage(CHECKS, s(R.string.pt_s_checks), R.drawable.pt_ic_clock, s(R.string.pt_s_checks_desc), listOf(
        SettingsSection(null, listOf(
            SettingsRow.Choice(s(R.string.pt_s_every), s(R.string.pt_s_every_info), {
                listOf(12 to s(R.string.pt_s_12h), 24 to s(R.string.pt_s_24h), 168 to s(R.string.pt_s_week), 0 to s(R.string.pt_s_ask))
            }, { prefs.everyHours }, { prefs.everyHours = it; Checks.schedule(this, again = true); screen.draw() }),
            SettingsRow.Choice(s(R.string.pt_s_at), s(R.string.pt_s_at_info), { hours() }, { prefs.checkHour }, { prefs.checkHour = it; Checks.schedule(this, again = true) }, visible = { prefs.everyHours != 0 }),
            SettingsRow.Toggle(s(R.string.pt_s_wifi), s(R.string.pt_s_wifi_info), { prefs.wifiOnly }, { prefs.wifiOnly = it; Checks.schedule(this, again = true) }, visible = { prefs.everyHours != 0 }),
        )),
        SettingsSection(null, listOf(
            SettingsRow.Action(s(R.string.pt_s_last), value = { Words.checked(this, Checks.last(this)).replaceFirstChar { it.titlecase() } }, tappable = false) {},
            SettingsRow.Note(s(R.string.pt_s_battery)),
        )),
    ))

    /** Every shop being watched, and how reading its prices is going. */
    private fun shops(): SettingsPage {
        val by = store.all().filter { it.watching }.flatMap { it.links }.groupBy { it.shop }.toSortedMap(String.CASE_INSENSITIVE_ORDER)
        val rows = by.map { (shop, links) ->
            val bad = links.firstOrNull { !it.manual && it.problem.isNotEmpty() && it.problem != Problem.OFFLINE.key }
            SettingsRow.Action(shop, bad?.let { Words.problem(this, it.problem) + "\n\n" + s(R.string.pt_s_shop_help) }, value = {
                when {
                    bad != null -> s(R.string.pt_s_shop_bad)
                    links.all { it.manual } -> s(R.string.pt_typed_by_you)
                    links.any { it.price != null } -> s(R.string.pt_s_shop_ok)
                    else -> s(R.string.pt_not_checked)
                }
            }, tappable = false) {}
        }
        return SettingsPage(SHOPS, s(R.string.pt_s_shops), R.drawable.pt_ic_shop, s(R.string.pt_s_shops_desc), listOf(
            SettingsSection(null, rows.ifEmpty { listOf(SettingsRow.Note(s(R.string.pt_s_no_shops))) }),
            SettingsSection(s(R.string.pt_s_how), listOf(SettingsRow.Note(s(R.string.pt_s_how_text)))),
        ))
    }

    private fun notifications() = SharedPages.notifications(this, NOTIFY, s(R.string.pt_s_notify_desc), listOf(
        SettingsSection(s(R.string.pt_s_new), listOf(
            SettingsRow.Note(s(R.string.pt_s_new_note)),
            SettingsRow.Toggle(s(R.string.pt_a_sale), s(R.string.pt_a_sale_info), { prefs.newSale }, { prefs.newSale = it }),
            SettingsRow.Toggle(s(R.string.pt_a_any), s(R.string.pt_a_any_info), { prefs.newAny }, { prefs.newAny = it }),
            SettingsRow.Toggle(s(R.string.pt_a_lowest), s(R.string.pt_a_lowest_info), { prefs.newLowest }, { prefs.newLowest = it }),
            SettingsRow.Toggle(s(R.string.pt_a_stock), s(R.string.pt_a_stock_info), { prefs.newStock }, { prefs.newStock = it }),
        )),
        SettingsSection(s(R.string.pt_s_when), listOf(
            SettingsRow.Toggle(s(R.string.pt_s_together), s(R.string.pt_s_together_info), { prefs.together }, { prefs.together = it }),
            SettingsRow.Toggle(s(R.string.pt_s_quiet), s(R.string.pt_s_quiet_info), { prefs.quiet }, { prefs.quiet = it; screen.draw() }),
            SettingsRow.Choice(s(R.string.pt_s_quiet_from), null, { hours() }, { prefs.quietFrom }, { prefs.quietFrom = it }, visible = { prefs.quiet }),
            SettingsRow.Choice(s(R.string.pt_s_quiet_to), null, { hours() }, { prefs.quietTo }, { prefs.quietTo = it }, visible = { prefs.quiet }),
            SettingsRow.Toggle(s(R.string.pt_s_unreadable), s(R.string.pt_s_unreadable_info), { prefs.sayUnreadable }, { prefs.sayUnreadable = it }),
        )),
    ))

    private fun lastBackup() = TrackerBackup.lastProblem(this) ?: TrackerBackup.last(this).let { if (it == 0L) s(R.string.pt_b_never) else Words.date(this, it) }

    private fun backupRows(): List<SettingsRow> = listOf(
        SettingsRow.Action(s(R.string.pt_b_now), s(R.string.pt_b_now_info), value = { lastBackup() }) {
            if (TrackerBackup.folder(this) == null) pick() else background({ TrackerBackup.backUp(this) }) { problem, other ->
                toast(problem ?: other ?: s(R.string.pt_b_done))
                screen.draw()
            }
        },
        SettingsRow.Toggle(s(R.string.pt_b_daily), s(R.string.pt_b_daily_info), { TrackerBackup.daily(this) }, { on -> if (on && TrackerBackup.folder(this) == null) pick() else TrackerBackup.setDaily(this, on) }),
        SettingsRow.Action(s(R.string.pt_b_folder), s(R.string.pt_b_folder_info), value = { TrackerBackup.folderName(this) ?: s(R.string.pt_b_pick) }) { pick() },
        org.plentysoftware.share.PlentyBackupLock.row(this) { screen.draw() },
        SettingsRow.Action(s(R.string.pt_b_restore), s(R.string.pt_b_restore_info)) {
            try {
                pickRestore.launch(arrayOf("*/*"))
            } catch (_: Exception) {
                toast(R.string.pt_no_app)
            }
        },
    )

    private fun pick() = try {
        pickFolder.launch(null as Uri?)
    } catch (_: Exception) {
        toast(R.string.pt_no_app)
    }

    companion object {
        const val CHECKS = "price_checks"
        const val SHOPS = "shops"
        const val NOTIFY = "notify"
        const val REPO = "https://github.com/plentysoftware/plenty-price-tracker"
    }
}
