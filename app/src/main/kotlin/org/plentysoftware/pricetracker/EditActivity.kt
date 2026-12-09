package org.plentysoftware.pricetracker

import android.content.ClipboardManager
import android.content.Intent
import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.getProperTextColor
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import org.fossify.commons.extensions.toast
import org.json.JSONObject
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.PlentyUi

/** Adding something to watch, or changing one: what it is, and a link to it at each shop. Each link's price is read as it's added. */
class EditActivity : TrackerActivity() {
    private lateinit var topBar: PlentyTopBar
    private lateinit var scroll: ScrollView
    private lateinit var nameField: EditText
    private lateinit var linkField: EditText
    private lateinit var linksBox: LinearLayout
    private lateinit var alertsBox: LinearLayout
    private var t = Thing()
    private var isNew = true
    private var before = ""
    /** Links being read right now. */
    private val reading = HashSet<String>()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val existing = intent.getStringExtra(EXTRA_ID)?.let { store.get(it) }
        isNew = existing == null
        t = existing ?: Thing(alerts = prefs.newAlerts())
        before = t.data().toString()
        savedInstanceState?.getString("thing")?.let { try { t = Thing.fromJson(JSONObject(it)) } catch (_: Exception) {} }
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        topBar = PlentyTopBar(this)
        topBar.showBack { leave() }
        topBar.setTitle(getString(if (isNew) R.string.pt_add else R.string.pt_edit))
        scroll = ScrollView(this).apply { clipToPadding = false }
        root.addView(topBar, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        root.addView(scroll, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        setContentView(root)
        androidx.core.view.WindowCompat.setDecorFitsSystemWindows(window, false)
        androidx.core.view.ViewCompat.setOnApplyWindowInsetsListener(scroll) { v, insets ->
            val b = insets.getInsets(androidx.core.view.WindowInsetsCompat.Type.navigationBars() or androidx.core.view.WindowInsetsCompat.Type.ime()).bottom
            v.setPadding(Bits.dp(this, 16), Bits.dp(this, 8), Bits.dp(this, 16), b + Bits.dp(this, 24))
            insets
        }
        build()
        if (savedInstanceState == null) intent.getStringExtra(EXTRA_LINKS)?.let { addLinks(it) }
        else t.links.filter { it.price == null && it.checked == 0L }.forEach { read(it) }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString("thing", t.copy(name = nameField.text.toString().trim()).toJson().toString())
    }

    override fun onResume() {
        super.onResume()
        topBar.colour()
        window.setStatusBarAppearance(PlentyTheme.shownBarColor(this))
        window.setNavigationBarAppearance(getProperBackgroundColor())
        scroll.setBackgroundColor(getProperBackgroundColor())
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() = leave()

    private fun leave() {
        val now = t.copy(name = nameField.text.toString().trim())
        if (isNew && now.name.isEmpty() && now.links.isEmpty() || !isNew && now.data().toString() == before) {
            finish()
            return
        }
        PlentyDialogs.show(this, getString(R.string.pt_leave_q), getString(R.string.pt_leave_text), getString(R.string.pt_leave), { finish() }, getString(R.string.pt_keep_editing))
    }

    private fun build() {
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        val name = Bits.field(this, getString(R.string.pt_name), t.name, Bits.TEXT, getString(R.string.pt_name_hint))
        nameField = name.second
        nameField.filters = arrayOf(android.text.InputFilter.LengthFilter(200))
        col.addView(name.first)
        col.addView(Bits.label(this, getString(R.string.pt_where)))
        linksBox = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        col.addView(linksBox)
        val link = Bits.field(this, getString(R.string.pt_link), "", Bits.ADDRESS, getString(R.string.pt_link_hint))
        linkField = link.second
        linkField.setOnEditorActionListener { _, action, _ ->
            if (action == EditorInfo.IME_ACTION_DONE) {
                fromField()
                true
            } else false
        }
        col.addView(link.first)
        val row = LinearLayout(this)
        fun add(v: View) = row.addView(v, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1f).apply { if (row.childCount > 0) marginStart = Bits.dp(this@EditActivity, 10) })
        add(Bits.button(this, getString(R.string.pt_paste), false) { paste() })
        add(Bits.button(this, getString(R.string.pt_add_link), false) { fromField() })
        col.addView(row)
        col.addView(PlentyUi.text(this, getString(R.string.pt_link_tip), 0.85f, color = PlentyTheme.readableHint(getProperTextColor(), getProperBackgroundColor())).apply { setPadding(Bits.dp(this@EditActivity, 4), Bits.dp(this@EditActivity, 8), 0, 0) })
        if (isNew) col.addView(Bits.label(this, getString(R.string.pt_alerts)))
        alertsBox = Bits.card(this, vertical = true) { setPadding(Bits.dp(this@EditActivity, 16), 0, Bits.dp(this@EditActivity, 16), 0) }
        if (isNew) col.addView(alertsBox)
        col.addView(Bits.button(this, getString(if (isNew) R.string.pt_start else R.string.pt_save), true) { save() }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = Bits.dp(this@EditActivity, 18) })
        scroll.addView(col)
        drawLinks()
        drawAlerts()
    }

    private fun drawAlerts() {
        alertsBox.removeAllViews()
        AlertRows.rows(this, t.alerts, t.best()?.currency.orEmpty()) { t = t.copy(alerts = it); drawAlerts() }.forEach { alertsBox.addView(it, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)) }
    }

    private fun drawLinks() {
        linksBox.removeAllViews()
        if (t.links.isEmpty()) linksBox.addView(PlentyUi.text(this, getString(R.string.pt_no_links), 0.95f).apply { setPadding(Bits.dp(this@EditActivity, 4), 0, 0, Bits.dp(this@EditActivity, 4)) })
        for (l in t.links) {
            val price = l.price
            val sub = when {
                l.id in reading -> getString(R.string.pt_reading)
                l.problem.isNotEmpty() -> Words.problem(this, l.problem)
                l.guess -> getString(R.string.pt_guess)
                else -> Web.host(l.url).removePrefix("www.")
            }
            val end = LinearLayout(this).apply {
                gravity = android.view.Gravity.CENTER_VERTICAL
                if (price != null) addView(PlentyUi.text(context, Words.price(context, price, l.currency), 1.15f, bold = true))
                addView(PlentyUi.iconButton(context, org.fossify.commons.R.drawable.ic_cross_vector, getString(R.string.pt_remove_x, l.shop), getProperTextColor()) {
                    t = t.copy(links = t.links.filter { it.id != l.id })
                    drawLinks()
                })
            }
            linksBox.addView(Bits.row(this, if (price != null) org.fossify.commons.R.drawable.ic_check_vector else R.drawable.pt_ic_shop, l.shop, sub, end))
        }
    }

    private fun paste() {
        val text = try {
            getSystemService(ClipboardManager::class.java).primaryClip?.getItemAt(0)?.coerceToText(this)?.toString()
        } catch (_: Exception) {
            null
        }
        if (Web.findAll(text).isEmpty()) toast(R.string.pt_nothing_to_paste) else addLinks(text!!)
    }

    private fun fromField(): Boolean {
        val s = linkField.text.toString().trim()
        if (s.isEmpty()) return true
        val ok = addLinks(s)
        if (ok) linkField.setText("")
        return ok
    }

    /** Adds every link in [text]. Says so when there's none, or it's there already. */
    private fun addLinks(text: String): Boolean {
        val urls = Web.findAll(text).ifEmpty { listOfNotNull(Web.clean(text)) }
        if (urls.isEmpty()) {
            toast(R.string.pt_not_a_link)
            return false
        }
        val fresh = urls.filter { u -> t.links.none { it.url == u } }.take(Thing.MAX_LINKS - t.links.size)
        if (fresh.isEmpty()) toast(R.string.pt_already_there)
        val links = fresh.map { Link(url = it, shop = Web.shopName(it)) }
        t = t.copy(links = t.links + links)
        links.forEach { read(it) }
        drawLinks()
        return true
    }

    private fun read(l: Link) {
        reading.add(l.id)
        val app = applicationContext
        background({ Reader.read(app, l.url) }) { r, _ ->
            reading.remove(l.id)
            val now = System.currentTimeMillis()
            val found = r?.reading
            t = t.copy(
                links = t.links.map { x -> if (x.id != l.id) x else if (found != null) x.read(found, now) else x.failed(r?.problem ?: Problem.NO_PRICE, now) },
                image = t.image.ifEmpty { found?.image.orEmpty() },
            )
            // the shop's own name for it, only where nothing's been typed
            if (found != null && found.name.isNotEmpty() && nameField.text.isBlank() && !nameField.hasFocus()) nameField.setText(found.name.take(80))
            drawLinks()
        }
    }

    private fun save() {
        if (!fromField()) return
        val name = nameField.text.toString().trim().ifEmpty { if (reading.isEmpty() && t.links.isNotEmpty()) t.links.first().shop else "" }
        if (name.isEmpty()) {
            nameField.requestFocus()
            toast(R.string.pt_needs_name)
            return
        }
        if (t.links.isEmpty()) {
            toast(R.string.pt_needs_link)
            return
        }
        val here = store.get(t.id)
        // a check may have read something newer while this was open
        val done = t.copy(name = name, rev = here?.rev ?: 0, links = t.links.map { l -> here?.links?.firstOrNull { it.id == l.id && it.checked > l.checked } ?: l })
        store.save(done)
        val app = applicationContext
        val unread = done.links.any { it.checked == 0L && !it.manual }
        Thread {
            ThingStore.get(app).fetchPicture(done)
            if (unread) Checks.run(app, force = false, notify = false, only = done.id)
        }.start()
        if (isNew) startActivity(Intent(this, ItemActivity::class.java).putExtra(ItemActivity.EXTRA_ID, done.id))
        finish()
    }

    companion object {
        const val EXTRA_ID = "id"
        const val EXTRA_LINKS = "links"
    }
}
