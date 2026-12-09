package org.plentysoftware.pricetracker

import android.content.Intent
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.ScrollView
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.getProperTextColor
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import org.fossify.commons.extensions.toast
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyListItem
import org.plentysoftware.ui.PlentyMenu
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.ask
import org.plentysoftware.ui.choose
import org.plentysoftware.ui.list

/** One thing: its best price, the price over time, every shop, and when to tell you. */
class ItemActivity : TrackerActivity() {
    private lateinit var topBar: PlentyTopBar
    private lateinit var scroll: ScrollView
    private var id = ""
    private var range = 30
    private var checking = false
    private val redraw: () -> Unit = { runOnUiThread { if (!isFinishing && !isDestroyed) draw() } }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        id = intent.getStringExtra(EXTRA_ID).orEmpty()
        range = savedInstanceState?.getInt("range") ?: 30
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        topBar = PlentyTopBar(this)
        topBar.showBack { leave() }
        scroll = ScrollView(this).apply { clipToPadding = false }
        root.addView(topBar, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        root.addView(scroll, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        setContentView(root)
        androidx.core.view.WindowCompat.setDecorFitsSystemWindows(window, false)
        androidx.core.view.ViewCompat.setOnApplyWindowInsetsListener(scroll) { v, insets ->
            val b = insets.getInsets(androidx.core.view.WindowInsetsCompat.Type.navigationBars()).bottom
            v.setPadding(Bits.dp(this, 14), Bits.dp(this, 8), Bits.dp(this, 14), b + Bits.dp(this, 24))
            insets
        }
    }

    /** Back to the list, even when a notification opened this. */
    private fun leave() {
        if (isTaskRoot) startActivity(Intent(this, MainActivity::class.java))
        finish()
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() = leave()

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putInt("range", range)
    }

    override fun onResume() {
        super.onResume()
        topBar.colour()
        window.setStatusBarAppearance(PlentyTheme.shownBarColor(this))
        window.setNavigationBarAppearance(getProperBackgroundColor())
        scroll.setBackgroundColor(getProperBackgroundColor())
        store.onChange(redraw)
        draw()
    }

    override fun onPause() {
        super.onPause()
        store.offChange(redraw)
    }

    private fun money(p: Double, l: Link? = null) = Words.price(this, p, l?.currency.orEmpty())

    private fun draw() {
        val t = store.get(id) ?: run {
            finish()
            return
        }
        topBar.setTitle(t.name)
        topBar.setSubtitle(if (checking) getString(R.string.pt_checking) else null)
        topBar.clearActions()
        topBar.addAction(org.fossify.commons.R.drawable.ic_edit_vector, getString(R.string.pt_edit)) { edit() }
        topBar.addAction(org.fossify.commons.R.drawable.ic_three_dots_vector, getString(R.string.pt_more)) { more(t, it) }
        topBar.colour()
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        top(col, t)
        if (t.links.any { it.history.isNotEmpty() }) history(col, t)
        shops(col, t)
        if (t.watching) alerts(col, t)
        buttons(col, t)
        val y = scroll.scrollY
        scroll.removeAllViews()
        scroll.addView(col)
        scroll.post { scroll.scrollTo(0, y) }
    }

    private fun top(col: LinearLayout, t: Thing) {
        val best = t.best()
        col.addView(Bits.card(this) {
            addView(Bits.photo(this@ItemActivity, t, 84, 18))
            val words = LinearLayout(this@ItemActivity).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(Bits.dp(this@ItemActivity, 16), 0, 0, 0)
            }
            fun pill(s: String, c: Int) = words.addView(Bits.pill(this@ItemActivity, s, c), LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT))
            val price = best?.price
            if (t.archived == Thing.BOUGHT) pill(getString(R.string.pt_bought), Bits.GREEN)
            else if (t.archived == Thing.STOPPED) pill(getString(R.string.pt_stopped_watching), Bits.GREY)
            else if (price != null) {
                val low = t.lowestEver()
                val below = t.alerts.below
                if (below != null && price <= below) pill(getString(R.string.pt_at_your_price, money(below, best)), Bits.GREEN)
                else if (low != null && price <= low + 0.004 && (t.highestEver() ?: price) > price + 0.004) pill(getString(R.string.pt_lowest_yet), Bits.GREEN)
                else if (best.onSale) pill(getString(R.string.pt_on_sale), Bits.GREEN)
            }
            val paid = t.paid
            words.addView(PlentyUi.text(this@ItemActivity, (if (t.archived == Thing.BOUGHT && paid != null) paid else price)?.let { money(it, best) } ?: getString(R.string.pt_no_price_yet), if (price != null || paid != null) 2f else 1.2f, bold = true))
            val line = ArrayList<String>()
            if (t.archived == Thing.BOUGHT && t.paidShop.isNotEmpty()) line.add(t.paidShop) else best?.let { line.add(it.shop) }
            val first = t.firstBest()
            if (t.watching && price != null && first != null && Math.abs(first - price) > 0.004)
                line.add(getString(if (price < first) R.string.pt_less_than_added else R.string.pt_more_than_added, money(Math.abs(first - price), best)))
            t.saved()?.takeIf { !t.watching }?.let { line.add(getString(R.string.pt_saved, money(it, best))) }
            if (line.isNotEmpty()) words.addView(PlentyUi.text(this@ItemActivity, line.joinToString(" · "), 0.9f, color = PlentyTheme.readableHint(getProperTextColor(), PlentyUi.cardColor(this@ItemActivity))))
            addView(words, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        })
    }

    private fun history(col: LinearLayout, t: Thing) {
        col.addView(Bits.label(this, getString(R.string.pt_history)))
        col.addView(Bits.card(this, vertical = true) {
            val chips = listOf(30 to R.string.pt_30_days, 90 to R.string.pt_3_months, 0 to R.string.pt_all_time).map { (days, name) -> Bits.chip(this@ItemActivity, getString(name), range == days) { range = days; draw() } }
            addView(Bits.flow(this@ItemActivity, chips))
            val from = if (range == 0) 0L else System.currentTimeMillis() - range * Thing.DAY
            addView(ChartView(this@ItemActivity, t, from), LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, Bits.dp(this@ItemActivity, 170)).apply { topMargin = Bits.dp(this@ItemActivity, 10) })
            if (t.links.size > 1) addView(Bits.flow(this@ItemActivity, t.links.mapIndexedNotNull { i, l -> if (l.history.isEmpty()) null else key(l.shop, ChartView.colour(this@ItemActivity, i)) }, 14).apply { setPadding(0, Bits.dp(this@ItemActivity, 8), 0, 0) })
            val below = t.alerts.below
            val low = t.lowestEver()
            val high = t.highestEver()
            val facts = listOfNotNull(
                low?.let { getString(R.string.pt_lowest_is, money(it, t.best())) }, high?.takeIf { it != low }?.let { getString(R.string.pt_highest_is, money(it, t.best())) },
                below?.let { getString(R.string.pt_dashed, money(it, t.best())) },
            )
            if (facts.isNotEmpty()) addView(PlentyUi.text(this@ItemActivity, facts.joinToString(" · "), 0.85f, color = PlentyTheme.readableHint(getProperTextColor(), PlentyUi.cardColor(this@ItemActivity))).apply { setPadding(0, Bits.dp(this@ItemActivity, 8), 0, 0) })
        })
    }

    private fun key(name: String, colour: Int): View = LinearLayout(this).apply {
        gravity = Gravity.CENTER_VERTICAL
        addView(View(context).apply { background = PlentyUi.rounded(context, colour, 2) }, LinearLayout.LayoutParams(Bits.dp(context, 14), Bits.dp(context, 4)).apply { marginEnd = Bits.dp(context, 6) })
        addView(PlentyUi.text(context, name, 0.85f))
    }

    private fun shops(col: LinearLayout, t: Thing) {
        col.addView(Bits.label(this, getString(R.string.pt_shops_title)))
        if (t.links.isEmpty()) col.addView(PlentyUi.text(this, getString(R.string.pt_no_shops_text), 0.95f).apply { setPadding(Bits.dp(this@ItemActivity, 6), 0, 0, Bits.dp(this@ItemActivity, 8)) })
        for (l in t.links.sortedBy { it.price ?: Double.MAX_VALUE }) {
            val price = l.price
            val was = l.was
            val bad = l.problem.isNotEmpty() && l.problem != Problem.OFFLINE.key
            val lines = listOfNotNull(
                if (bad) Words.problem(this, l.problem) else null,
                if (l.inStock == false) getString(R.string.pt_out_of_stock) else if (l.onSale && was != null) getString(R.string.pt_on_sale_was, money(was, l)) else null,
                if (l.manual) getString(R.string.pt_typed_by_you) else Words.checked(this, l.checked).replaceFirstChar { it.titlecase() },
                if (l.guess && !bad) getString(R.string.pt_guess) else null,
            )
            col.addView(Bits.row(this, R.drawable.pt_ic_shop, l.shop, lines.joinToString("\n"), PlentyUi.text(this, price?.let { money(it, l) } ?: "", 1.15f, bold = true).apply { setPadding(Bits.dp(this@ItemActivity, 8), 0, 0, 0) }) { shopMenu(l) }
                .apply { contentDescription = listOfNotNull(l.shop, price?.let { money(it, l) }, lines.joinToString(". ")).joinToString(". ") })
        }
        col.addView(Bits.button(this, getString(R.string.pt_add_shop), false, org.fossify.commons.R.drawable.ic_plus_vector) { edit() }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = Bits.dp(this@ItemActivity, 6) })
    }

    private fun shopMenu(l: Link) {
        PlentyDialogs.choose(this, l.shop, Web.host(l.url), listOf(
            PlentyChoice(getString(R.string.pt_open_shop), getString(R.string.pt_open_shop_info)) { openShop(l.url) },
            PlentyChoice(getString(R.string.pt_read_here), getString(R.string.pt_read_here_info)) { startActivity(Intent(this, ShopActivity::class.java).putExtra(ShopActivity.EXTRA_ID, id).putExtra(ShopActivity.EXTRA_LINK, l.id)) },
            PlentyChoice(getString(R.string.pt_type_price), getString(R.string.pt_type_price_info)) { typePrice(l) },
        ) + (if (l.manual) listOf(PlentyChoice(getString(R.string.pt_check_itself), getString(R.string.pt_check_itself_info)) { link(l.id) { it.copy(manual = false) }; check() }) else emptyList()) +
            PlentyChoice(getString(R.string.pt_remove_shop), null, danger = true) {
                PlentyDialogs.show(this, getString(R.string.pt_remove_shop_q, l.shop), getString(R.string.pt_remove_shop_text), getString(R.string.pt_remove_shop), { store.update(id) { t -> t.copy(links = t.links.filter { it.id != l.id }) } }, getString(org.fossify.commons.R.string.cancel))
            })
    }

    private fun link(linkId: String, change: (Link) -> Link) = store.update(id) { t -> t.copy(links = t.links.map { if (it.id == linkId) change(it) else it }) }

    private fun typePrice(l: Link) = PlentyDialogs.ask(this, getString(R.string.pt_type_price), getString(R.string.pt_price_hint), l.price?.let { plain(it) }.orEmpty(), note = getString(R.string.pt_type_price_note), inputType = Bits.MONEY) { s ->
        val p = PageReader.money(s)?.takeIf { it > 0 }
        if (p == null) toast(R.string.pt_not_a_price) else link(l.id) { it.typed(p, System.currentTimeMillis()).copy(manual = true) }
    }

    private fun plain(p: Double) = if (p == Math.rint(p)) p.toLong().toString() else String.format(java.util.Locale.US, "%.2f", p)

    private fun alerts(col: LinearLayout, t: Thing) {
        col.addView(Bits.label(this, getString(R.string.pt_alerts)))
        col.addView(Bits.card(this, vertical = true) {
            setPadding(Bits.dp(this@ItemActivity, 16), 0, Bits.dp(this@ItemActivity, 16), 0)
            val a = t.alerts
            val screen = this@ItemActivity
            fun set(x: Alerts) = store.update(screen.id) { it.copy(alerts = x) }
            AlertRows.rows(screen, a, t.best()?.currency.orEmpty(), ::set).forEach { addView(it, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)) }
        })
    }

    private fun buttons(col: LinearLayout, t: Thing) {
        val row = LinearLayout(this).apply { setPadding(0, Bits.dp(context, 16), 0, 0) }
        fun add(v: View) = row.addView(v, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1f).apply { if (row.childCount > 0) marginStart = Bits.dp(this@ItemActivity, 10) })
        if (t.watching) {
            add(Bits.button(this, getString(R.string.pt_bought_it), true) { bought(t) })
            add(Bits.button(this, getString(R.string.pt_stop), false) { archive(Thing.STOPPED); toast(R.string.pt_moved_to_archive); leave() })
        } else add(Bits.button(this, getString(R.string.pt_watch_again), true) {
            store.update(id) { it.copy(archived = "", archivedAt = 0, paid = null, paidShop = "") }
            check()
        })
        col.addView(row)
    }

    private fun archive(kind: String, paid: Double? = null, shop: String = "") = store.update(id) { it.copy(archived = kind, archivedAt = System.currentTimeMillis(), paid = paid, paidShop = shop) }

    private fun bought(t: Thing) {
        val ask: (String, Double?) -> Unit = { shop, price ->
            PlentyDialogs.ask(this, getString(R.string.pt_what_paid), getString(R.string.pt_price_hint), price?.let { plain(it) }.orEmpty(), inputType = Bits.MONEY) { s ->
                val p = PageReader.money(s)?.takeIf { it > 0 }
                if (p == null) toast(R.string.pt_not_a_price) else {
                    archive(Thing.BOUGHT, p, shop)
                    toast(R.string.pt_moved_to_archive)
                    leave()
                }
            }
        }
        if (t.links.size < 2) ask(t.links.firstOrNull()?.shop.orEmpty(), t.best()?.price)
        else PlentyDialogs.choose(this, getString(R.string.pt_where_bought), null, t.links.sortedBy { it.price ?: Double.MAX_VALUE }.map { l -> PlentyChoice(l.shop, l.price?.let { money(it, l) }) { ask(l.shop, l.price) } } + PlentyChoice(getString(R.string.pt_somewhere_else)) { ask("", null) })
    }

    private fun edit() = startActivity(Intent(this, EditActivity::class.java).putExtra(EditActivity.EXTRA_ID, id))

    private fun check() {
        if (checking) return
        checking = true
        draw()
        val app = applicationContext
        Thread {
            if (!Checks.run(app, force = true, notify = false, only = id)) runOnUiThread { toast(R.string.pt_check_not_finished) }
            checking = false
            redraw()
        }.start()
    }

    private fun more(t: Thing, anchor: View) {
        val items = listOfNotNull(
            if (t.links.any { !it.manual }) PlentyListItem(getString(R.string.pt_check_now), getString(R.string.pt_check_now_info)) { check() } else null,
            PlentyListItem(getString(R.string.pt_send), getString(R.string.pt_send_info)) {
                org.plentysoftware.share.SendOnce(this, t.name, TrackerData.sendText(t), shareText = (listOf(t.name) + t.links.map { l -> l.shop + (l.price?.let { ": " + money(it, l) } ?: "") + "\n" + l.url }).joinToString("\n\n"))
            },
            PlentyListItem(getString(R.string.pt_delete), getString(R.string.pt_delete_info), danger = true) {
                PlentyDialogs.show(this, getString(R.string.pt_delete_q, t.name), getString(R.string.pt_delete_info), getString(R.string.pt_delete), {
                    store.offChange(redraw)
                    store.delete(id)
                    org.plentysoftware.bin.PlentyBin.tellOnce(this)
                    leave()
                }, getString(org.fossify.commons.R.string.cancel))
            },
        )
        if (PlentyMenu.show(anchor, items) == null) PlentyDialogs.list(this, t.name, null, items)
    }

    companion object {
        const val EXTRA_ID = "id"
    }
}

/** The alert switches, the same on a thing's page and while adding one. */
object AlertRows {
    fun rows(a: TrackerActivity, now: Alerts, currency: String, set: (Alerts) -> Unit): List<View> {
        val below = now.below
        fun askBelow() = PlentyDialogs.ask(a, a.getString(R.string.pt_a_below), a.getString(R.string.pt_price_hint), below?.let { if (it == Math.rint(it)) it.toLong().toString() else it.toString() }.orEmpty(), note = a.getString(R.string.pt_a_below_note), inputType = Bits.MONEY) { s ->
            val p = PageReader.money(s)?.takeIf { it > 0 }
            if (p == null) a.toast(R.string.pt_not_a_price) else set(now.copy(below = p))
        }
        return listOf(
            Bits.switchRow(a, a.getString(R.string.pt_a_below), below?.let { Words.price(a, it, currency) }, below != null, true) { on -> if (on) askBelow() else set(now.copy(below = null)) },
            Bits.switchRow(a, a.getString(R.string.pt_a_sale), null, now.sale, false) { set(now.copy(sale = it)) },
            Bits.switchRow(a, a.getString(R.string.pt_a_any), null, now.any, false) { set(now.copy(any = it)) },
            Bits.switchRow(a, a.getString(R.string.pt_a_lowest), null, now.lowest, false) { set(now.copy(lowest = it)) },
            Bits.switchRow(a, a.getString(R.string.pt_a_stock), null, now.stock, false) { set(now.copy(stock = it)) },
        )
    }
}
