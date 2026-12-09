package org.plentysoftware.pricetracker

import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import org.fossify.commons.extensions.toast
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyBottomBar
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.choose

/** Watching and Archive, with Settings the third tab. The + button adds something to watch. */
class MainActivity : TrackerActivity() {
    private lateinit var topBar: PlentyTopBar
    private lateinit var bottomBar: PlentyBottomBar
    private lateinit var content: FrameLayout
    private lateinit var fab: ImageView
    private var tab = Tabs.WATCHING
    private var query = ""
    private var chip = "all"
    private var archiveChip = "all"
    private var checking: String? = null
    private val redraw: () -> Unit = { runOnUiThread { if (!isFinishing && !isDestroyed) draw() } }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        tab = savedInstanceState?.getString("tab") ?: intent.getStringExtra(Tabs.EXTRA) ?: Tabs.WATCHING
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        topBar = PlentyTopBar(this)
        content = FrameLayout(this)
        bottomBar = PlentyBottomBar(this)
        root.addView(topBar, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        root.addView(content, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        root.addView(bottomBar, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        val frame = FrameLayout(this)
        frame.addView(root)
        fab = ImageView(this).apply {
            setImageResource(org.fossify.commons.R.drawable.ic_plus_vector)
            elevation = Bits.dp(this@MainActivity, 6).toFloat()
            val p = Bits.dp(this@MainActivity, 16)
            setPadding(p, p, p, p)
            contentDescription = getString(R.string.pt_add)
            Bits.clickable(this) { add() }
        }
        frame.addView(fab, FrameLayout.LayoutParams(Bits.dp(this, 60), Bits.dp(this, 60), Gravity.BOTTOM or Gravity.END))
        PlentyUi.placeFab(fab, bottomBar)
        setContentView(frame)
        androidx.core.view.WindowCompat.setDecorFitsSystemWindows(window, false)
        topBar.addAction(org.fossify.commons.R.drawable.plenty_ic_sync, getString(R.string.pt_check_now)) { checkNow() }
        topBar.addAction(org.fossify.commons.R.drawable.plenty_ic_sort, getString(R.string.pt_sort)) { pickSort() }
        topBar.enableSearch(getString(R.string.pt_search)) { q -> query = q; draw() }
        bottomBar.setTabs(Tabs.list(this), tab)
        bottomBar.onSelect = { id ->
            if (id == Tabs.SETTINGS) {
                startActivity(Intent(this, SettingsActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NO_ANIMATION))
            } else {
                tab = id
                draw()
            }
        }
        bottomBar.onReselect = { (content.getChildAt(0) as? ScrollView)?.smoothScrollTo(0, 0) }
        handleShared(intent)
        org.plentysoftware.welcome.PlentyWelcome.maybeShow(this)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        intent.getStringExtra(Tabs.EXTRA)?.let { tab = it }
        handleShared(intent)
    }

    /** A shop's page shared from the browser: a new thing to watch, or another shop for one. */
    private fun handleShared(i: Intent?) {
        if (i?.action != Intent.ACTION_SEND) return
        val links = Web.findAll(i.getStringExtra(Intent.EXTRA_TEXT))
        i.action = null
        if (links.isEmpty()) {
            toast(R.string.pt_no_link)
            return
        }
        val extra = links.joinToString("\n")
        fun go(id: String?) = startActivity(Intent(this, EditActivity::class.java).putExtra(EditActivity.EXTRA_LINKS, extra).putExtra(EditActivity.EXTRA_ID, id))
        val things = store.all().filter { it.watching }
        if (things.isEmpty()) {
            go(null)
            return
        }
        PlentyDialogs.choose(this, getString(R.string.pt_shared_title), Web.shopName(links.first()), listOf(PlentyChoice(getString(R.string.pt_shared_new)) { go(null) }) +
            things.sortedByDescending { it.updated }.take(40).map { t -> PlentyChoice(t.name, getString(R.string.pt_shared_another)) { go(t.id) } })
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString("tab", tab)
    }

    override fun onResume() {
        super.onResume()
        topBar.colour()
        if (bottomBar.selected != tab) bottomBar.select(tab)
        bottomBar.colour()
        val accent = PlentyTheme.buttonColor(this)
        fab.imageTintList = android.content.res.ColorStateList.valueOf(PlentyTheme.onColor(accent))
        fab.background = PlentyUi.rounded(this, accent, 20)
        val page = getProperBackgroundColor()
        window.setStatusBarAppearance(PlentyTheme.shownBarColor(this))
        window.setNavigationBarAppearance(page)
        content.setBackgroundColor(page)
        store.onChange(redraw)
        draw()
        TrackerSync.maybeSync(this)
        Checks.catchUp(this)
    }

    override fun onPause() {
        super.onPause()
        store.offChange(redraw)
    }

    // ------------------------------------------------------------------------------------------------ drawing

    private fun draw() {
        val all = store.all()
        if (tab == Tabs.ARCHIVE) {
            val list = all.filter { !it.watching }
            topBar.setTitle(getString(R.string.pt_archive))
            val saved = list.mapNotNull { it.saved() }.sum()
            val n = resources.getQuantityString(R.plurals.pt_things, list.size, list.size)
            topBar.setSubtitle(if (saved > 0) getString(R.string.pt_saved_so_far, n, Words.price(this, saved)) else n)
            topBar.setChips(listOf("all" to getString(R.string.pt_all), Thing.BOUGHT to getString(R.string.pt_bought), Thing.STOPPED to getString(R.string.pt_stopped)), archiveChip) { archiveChip = it; draw() }
            show(archive(list))
        } else {
            val list = all.filter { it.watching }
            topBar.setTitle(getString(R.string.pt_watching))
            topBar.setSubtitle(checking ?: getString(R.string.pt_count_checked, resources.getQuantityString(R.plurals.pt_things, list.size, list.size), Words.checked(this, list.flatMap { it.links }.maxOfOrNull { it.checked } ?: 0)))
            topBar.setChips(listOf("all" to getString(R.string.pt_all), "down" to getString(R.string.pt_dropped), "sale" to getString(R.string.pt_on_sale), "up" to getString(R.string.pt_went_up)), chip) { chip = it; draw() }
            show(watching(list))
        }
        fab.visibility = if (tab == Tabs.WATCHING) View.VISIBLE else View.GONE
    }

    private fun show(v: View) {
        val scroll = ScrollView(this).apply {
            isFillViewport = true
            clipToPadding = false
            setPadding(Bits.dp(this@MainActivity, 14), Bits.dp(this@MainActivity, 6), Bits.dp(this@MainActivity, 14), Bits.dp(this@MainActivity, 100))
            addView(v)
        }
        val old = content.getChildAt(0) as? ScrollView
        val y = if (old?.tag == tab) old.scrollY else 0
        scroll.tag = tab
        content.removeAllViews()
        content.addView(scroll)
        if (y > 0) scroll.post { scroll.scrollTo(0, y) }
    }

    private fun column() = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }

    private enum class State(val title: Int) { DOWN(R.string.pt_price_dropped), UP(R.string.pt_went_up), SAME(R.string.pt_no_change), LOOK(R.string.pt_needs_look) }

    private fun stateOf(t: Thing, now: Long): State {
        val ch = t.lastChange(now)
        return when {
            t.best() == null -> State.LOOK
            ch != null && ch.by < 0 -> State.DOWN
            ch != null -> State.UP
            t.links.any { it.onSale } -> State.DOWN
            t.needsLook -> State.LOOK
            else -> State.SAME
        }
    }

    private fun sorted(list: List<Thing>) = when (prefs.sort) {
        "price" -> list.sortedBy { it.best()?.price ?: Double.MAX_VALUE }
        "added" -> list.sortedByDescending { it.created }
        else -> list.sortedBy { it.name.lowercase() }
    }

    private fun watching(all: List<Thing>): View {
        val col = column()
        if (all.isEmpty()) {
            col.addView(Bits.empty(this, R.drawable.pt_ic_tag, getString(R.string.pt_empty), getString(R.string.pt_empty_text), getString(R.string.pt_add)) { add() })
            return col
        }
        val now = System.currentTimeMillis()
        val list = sorted(all.filter { it.matches(query) }).map { it to stateOf(it, now) }.filter { (t, s) ->
            when (chip) {
                "down" -> s == State.DOWN
                "up" -> s == State.UP
                "sale" -> t.links.any { it.onSale }
                else -> true
            }
        }
        if (list.isEmpty()) {
            col.addView(Bits.empty(this, org.fossify.commons.R.drawable.ic_search_vector, getString(R.string.pt_nothing), getString(R.string.pt_nothing_text), null, null))
            return col
        }
        if (prefs.sort == "state") for (s in State.values()) {
            val some = list.filter { it.second == s }
            if (some.isEmpty()) continue
            col.addView(Bits.label(this, getString(s.title)))
            some.forEach { col.addView(card(it.first, s, now)) }
        } else list.forEach { col.addView(card(it.first, it.second, now)) }
        return col
    }

    private fun card(t: Thing, s: State, now: Long): View {
        val best = t.best()
        val shops = t.links.size
        val sub = when {
            best == null -> t.links.joinToString(", ") { it.shop }.ifEmpty { getString(R.string.pt_no_shops) }
            shops > 1 -> getString(R.string.pt_best_of, best.shop, resources.getQuantityString(R.plurals.pt_shops, shops, shops))
            else -> best.shop
        }
        val ch = t.lastChange(now)
        val cur = best?.currency.orEmpty()
        val below = t.alerts.below
        val (status, colour) = when {
            best == null -> t.links.firstOrNull { it.problem.isNotEmpty() }?.let { Words.problem(this, it.problem) }.orEmpty().ifEmpty { getString(R.string.pt_not_checked) } to Bits.AMBER
            best.inStock == false -> getString(R.string.pt_out_of_stock) to Bits.AMBER
            below != null && best.price != null && best.price <= below -> getString(R.string.pt_at_your_price, Words.price(this, below, cur)) to Bits.GREEN
            ch != null -> Words.change(this, ch, cur) to if (ch.by < 0) Bits.GREEN else Bits.RED
            best.onSale -> getString(R.string.pt_on_sale_was, Words.price(this, best.was!!, cur)) to Bits.GREEN
            s == State.LOOK -> getString(R.string.pt_cant_read, t.links.first { it.problem.isNotEmpty() }.shop) to Bits.AMBER
            below != null -> getString(R.string.pt_waiting_for, Words.price(this, below, cur)) to Bits.AMBER
            else -> getString(R.string.pt_no_change) to Bits.GREY
        }
        return Bits.thingCard(this, t, sub, status, colour, best?.price?.let { Words.price(this, it, cur) }) { open(t) }
    }

    private fun archive(all: List<Thing>): View {
        val col = column()
        if (all.isEmpty()) {
            col.addView(Bits.empty(this, org.fossify.commons.R.drawable.plenty_ic_archive, getString(R.string.pt_archive_empty), getString(R.string.pt_archive_empty_text), null, null))
            return col
        }
        val list = all.filter { it.matches(query) && (archiveChip == "all" || it.archived == archiveChip) }.sortedByDescending { it.archivedAt }
        if (list.isEmpty()) col.addView(Bits.empty(this, org.fossify.commons.R.drawable.ic_search_vector, getString(R.string.pt_nothing), getString(R.string.pt_nothing_text), null, null))
        for ((kind, title) in listOf(Thing.BOUGHT to R.string.pt_bought, Thing.STOPPED to R.string.pt_stopped_watching)) {
            val some = list.filter { it.archived == kind }
            if (some.isEmpty()) continue
            col.addView(Bits.label(this, getString(title)))
            for (t in some) {
                val best = t.best()
                val sub = listOf(t.paidShop.ifEmpty { best?.shop.orEmpty() }, Words.date(this, t.archivedAt)).filter { it.isNotEmpty() }.joinToString(" · ")
                val saved = t.saved()
                val (status, colour) = when {
                    t.paid != null && saved != null -> getString(R.string.pt_paid_saved, Words.price(this, t.paid), Words.price(this, saved)) to Bits.GREEN
                    t.paid != null -> getString(R.string.pt_paid, Words.price(this, t.paid)) to Bits.GREY
                    best?.price != null -> getString(R.string.pt_last_price, Words.price(this, best.price, best.currency)) to Bits.GREY
                    else -> "" to Bits.GREY
                }
                col.addView(Bits.thingCard(this, t, sub, status, colour, null) { open(t) })
            }
        }
        return col
    }

    // ------------------------------------------------------------------------------------------------ doing

    private fun open(t: Thing) = startActivity(Intent(this, ItemActivity::class.java).putExtra(ItemActivity.EXTRA_ID, t.id))

    private fun add() {
        askNotifications()
        startActivity(Intent(this, EditActivity::class.java))
    }

    /** The first time something's added (the moment it makes sense): may the app tell you about prices? */
    private fun askNotifications() {
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission("android.permission.POST_NOTIFICATIONS") != android.content.pm.PackageManager.PERMISSION_GRANTED)
            requestPermissions(arrayOf("android.permission.POST_NOTIFICATIONS"), 41)
    }

    private fun checkNow() {
        if (store.all().none { it.watching && it.links.isNotEmpty() }) {
            toast(R.string.pt_nothing_to_check)
            return
        }
        if (Checks.isRunning) {
            toast(R.string.pt_checking_already)
            return
        }
        toast(R.string.pt_checking)
        val app = applicationContext
        // not tied to this screen: it carries on if you look at something else
        Thread {
            Checks.run(app, force = true, notify = false, progress = { n, of ->
                checking = getString(R.string.pt_checking_n, n + 1, of)
                redraw()
            })
            checking = null
            redraw()
        }.start()
    }

    private fun pickSort() {
        val names = listOf(R.string.pt_sort_state, R.string.pt_sort_name, R.string.pt_sort_price, R.string.pt_sort_added)
        PlentyDialogs.choose(this, getString(R.string.pt_sort), null, TrackerPrefs.SORTS.mapIndexed { i, k -> PlentyChoice(getString(names[i])) { prefs.sort = k; draw() } }, picked = TrackerPrefs.SORTS.indexOf(prefs.sort))
    }
}

/** The three tabs, the same on the list and on Settings. */
object Tabs {
    const val EXTRA = "tab"
    const val WATCHING = "watching"
    const val ARCHIVE = "archive"
    const val SETTINGS = "settings"

    fun list(c: android.content.Context) = listOf(
        PlentyBottomBar.Tab(WATCHING, R.drawable.pt_ic_eye, c.getString(R.string.pt_watching)),
        PlentyBottomBar.Tab(ARCHIVE, org.fossify.commons.R.drawable.plenty_ic_archive, c.getString(R.string.pt_archive)),
        PlentyBottomBar.Tab(SETTINGS, org.fossify.commons.R.drawable.ic_settings_cog_vector, c.getString(R.string.pt_settings)),
    )
}
