package org.plentysoftware.pricetracker

import android.os.Bundle
import android.view.ViewGroup
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.LinearLayout
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import org.fossify.commons.extensions.toast
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.ask

/**
 * The shop's page, on screen, for when its price can't be read by itself: tick its "I'm not a robot" box, or pick a size,
 * then Use this price. What the shop remembers here (that you're a person) helps the daily check too.
 */
class ShopActivity : TrackerActivity() {
    private lateinit var topBar: PlentyTopBar
    private lateinit var bottom: FrameLayout
    private var web: WebView? = null
    private var id = ""
    private var linkId = ""

    private fun link() = store.get(id)?.links?.firstOrNull { it.id == linkId }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        id = intent.getStringExtra(EXTRA_ID).orEmpty()
        linkId = intent.getStringExtra(EXTRA_LINK).orEmpty()
        val l = link() ?: run {
            finish()
            return
        }
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        topBar = PlentyTopBar(this)
        topBar.showBack { finish() }
        topBar.setTitle(l.shop)
        topBar.setSubtitle(Web.host(l.url))
        val page = try {
            WebView(this)
        } catch (_: Throwable) {
            toast(R.string.pt_no_webview)
            finish()
            return
        }
        web = page
        Reader.setUp(page, pictures = true)
        page.webViewClient = object : WebViewClient() {
            // web pages only (a shop's "open our app" link stays here), and the bar says whose page it is
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean = request.isForMainFrame && Web.clean(request.url.toString()) == null

            override fun onPageStarted(view: WebView, url: String?, favicon: android.graphics.Bitmap?) {
                topBar.setSubtitle(Web.host(url.orEmpty()))
            }

            override fun onRenderProcessGone(view: WebView, detail: android.webkit.RenderProcessGoneDetail): Boolean {
                finish()
                return true
            }
        }
        bottom = FrameLayout(this)
        bottom.addView(Bits.button(this, getString(R.string.pt_use_price), true) { use() }, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        root.addView(topBar, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        root.addView(page, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        root.addView(bottom, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        setContentView(root)
        androidx.core.view.WindowCompat.setDecorFitsSystemWindows(window, false)
        androidx.core.view.ViewCompat.setOnApplyWindowInsetsListener(bottom) { v, insets ->
            val b = insets.getInsets(androidx.core.view.WindowInsetsCompat.Type.navigationBars() or androidx.core.view.WindowInsetsCompat.Type.ime()).bottom
            v.setPadding(Bits.dp(this, 16), Bits.dp(this, 10), Bits.dp(this, 16), b + Bits.dp(this, 10))
            insets
        }
        page.loadUrl(l.url)
    }

    override fun onResume() {
        super.onResume()
        if (!::bottom.isInitialized) return
        topBar.colour()
        window.setStatusBarAppearance(PlentyTheme.shownBarColor(this))
        window.setNavigationBarAppearance(getProperBackgroundColor())
        bottom.setBackgroundColor(getProperBackgroundColor())
    }

    private fun use() {
        val w = web ?: return
        val l = link() ?: return
        if (!Web.sameSite(l.url, w.url.orEmpty())) {
            toast(getString(R.string.pt_other_site, l.shop))
            return
        }
        w.evaluateJavascript(PageReader.JS) { raw ->
            if (isFinishing || isDestroyed) return@evaluateJavascript
            val r = PageReader.fromPage(Reader.jsText(raw))
            if (r == null) type()
            else PlentyDialogs.show(this, getString(R.string.pt_is_it, Words.price(this, r.price, r.currency.ifEmpty { l.currency })), getString(R.string.pt_is_it_text, l.shop), getString(R.string.pt_yes), {
                val now = System.currentTimeMillis()
                // the person has looked at it, so a big jump is taken at once
                keep { it.copy(odd = r.price, manual = false).read(r.copy(guess = false), now) }
            }, getString(R.string.pt_no_type), { type() })
        }
    }

    private fun type() = PlentyDialogs.ask(this, getString(R.string.pt_type_price), getString(R.string.pt_price_hint), note = getString(R.string.pt_type_price_note), inputType = Bits.MONEY) { s ->
        val p = PageReader.money(s)?.takeIf { it > 0 }
        if (p == null) toast(R.string.pt_not_a_price) else keep { it.typed(p, System.currentTimeMillis()).copy(manual = true) }
    }

    private fun keep(change: (Link) -> Link) {
        store.update(id) { t -> t.copy(links = t.links.map { if (it.id == linkId) change(it) else it }) }
        toast(R.string.pt_price_saved)
        finish()
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        val w = web
        if (w != null && w.canGoBack()) w.goBack() else finish()
    }

    override fun onDestroy() {
        web?.let { (it.parent as? ViewGroup)?.removeView(it); it.destroy() }
        web = null
        super.onDestroy()
    }

    companion object {
        const val EXTRA_ID = "id"
        const val EXTRA_LINK = "link"
    }
}
