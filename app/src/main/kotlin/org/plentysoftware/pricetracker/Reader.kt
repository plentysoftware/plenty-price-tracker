package org.plentysoftware.pricetracker

import android.annotation.SuppressLint
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.view.View
import android.webkit.CookieManager
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import org.json.JSONObject
import org.json.JSONTokener
import java.io.IOException
import java.net.HttpURLConnection
import java.net.InetAddress
import java.net.URL
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** A price read off a page, or why not. */
class Result(val reading: Reading?, val problem: Problem?)

/**
 * Reads one shop's page, by the phone itself: a plain request first (quick, and light on data), then the hidden browser
 * for shops that turn plain requests away or draw their prices with scripts. Only the page you gave, only over https,
 * only out on the internet. Call from a background thread.
 */
object Reader {
    private const val MAX_PAGE = 8 * 1024 * 1024
    private const val MAX_IMAGE = 6 * 1024 * 1024
    const val AGENT = "Mozilla/5.0 (Linux; Android 14; Pixel 6a) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36"

    private class Page(val status: Int, val body: ByteArray, val url: String, val type: String)

    fun read(context: Context, link: String): Result {
        val url = Web.clean(link) ?: return Result(null, Problem.NOT_WEB)
        var blocked = false
        try {
            val p = get(url, "text/html,application/xhtml+xml", MAX_PAGE)
            when {
                p.status == 404 || p.status == 410 -> return Result(null, Problem.GONE)
                p.status >= 400 -> blocked = true
                else -> {
                    // sent to another of the shop's pages (a product it no longer sells goes to its list of others)
                    val html = String(p.body, Charsets.UTF_8)
                    if (PageReader.looksLikeCheck(html.take(3000))) blocked = true
                    else {
                        if (html.contains("cdn.shopify.com") || html.contains("Shopify.shop")) shopify(p.url)?.let { s ->
                            val r = PageReader.fromHtml(html, p.url)
                            return Result(s.copy(currency = r?.currency.orEmpty(), name = s.name.ifEmpty { r?.name.orEmpty() }, image = s.image.ifEmpty { r?.image.orEmpty() }), null)
                        }
                        PageReader.fromHtml(html, p.url)?.let { return Result(it, null) }
                    }
                }
            }
        } catch (_: NotAllowed) {
            return Result(null, Problem.NOT_WEB)
        } catch (_: java.net.UnknownHostException) {
            // a shop that's closed its website mustn't look like the phone being offline (that stops the whole check)
            return Result(null, if (online(context)) Problem.GONE else Problem.OFFLINE)
        } catch (_: IOException) {
            // some shops hang up on anything that isn't a browser
            if (!online(context)) return Result(null, Problem.OFFLINE)
            blocked = true
        } catch (_: Exception) {
            blocked = true
        }
        return HiddenBrowser.get(context).read(url, blocked)
    }

    private fun online(context: Context): Boolean = try {
        val cm = context.getSystemService(android.net.ConnectivityManager::class.java)
        cm.getNetworkCapabilities(cm.activeNetwork)?.hasCapability(android.net.NetworkCapabilities.NET_CAPABILITY_VALIDATED) == true
    } catch (_: Exception) {
        true
    }

    private fun shopify(page: String): Reading? = try {
        val base = page.substringBefore('?').trimEnd('/')
        if (!base.contains("/products/")) null
        else {
            val p = get("$base.js", "application/json", MAX_PAGE)
            if (p.status != 200) null else PageReader.fromShopify(JSONObject(String(p.body, Charsets.UTF_8)), Regex("[?&]variant=(\\d+)").find(page)?.groupValues?.get(1))
        }
    } catch (_: Exception) {
        null
    }

    /** The product's picture, or null when it isn't one. */
    fun picture(url: String): ByteArray? = try {
        val p = get(url, "image/*", MAX_IMAGE)
        p.body.takeIf { p.status == 200 && p.type.startsWith("image/") && !p.type.contains("svg") }
    } catch (_: Exception) {
        null
    }

    class NotAllowed : IOException()

    /** Whether every address a name has is out on the internet, so a page (or a redirect) can't send the app into your home. */
    fun isPublic(url: String, lookup: (String) -> List<InetAddress> = { InetAddress.getAllByName(it).toList() }): Boolean {
        val clean = Web.clean(url) ?: return false
        val all = lookup(Web.host(clean))
        return all.isNotEmpty() && all.none { it.isAnyLocalAddress || it.isMulticastAddress || org.plentysoftware.PlentyNet.isLocal(it) }
    }

    private fun get(url: String, accept: String, max: Int): Page {
        var address = url
        repeat(6) {
            if (!isPublic(address)) throw NotAllowed()
            val c = URL(address).openConnection() as HttpURLConnection
            try {
                c.instanceFollowRedirects = false
                c.connectTimeout = 15_000
                c.readTimeout = 20_000
                c.useCaches = false
                c.setRequestProperty("User-Agent", AGENT)
                c.setRequestProperty("Accept", accept)
                c.setRequestProperty("Accept-Language", "en-AU,en;q=0.9")
                val code = c.responseCode
                if (code in 300..399) {
                    val next = c.getHeaderField("Location") ?: return Page(code, ByteArray(0), address, "")
                    address = Web.clean(URL(URL(address), next).toString()) ?: throw NotAllowed()
                    return@repeat
                }
                if (code >= 400) return Page(code, ByteArray(0), address, "")
                val out = java.io.ByteArrayOutputStream()
                c.inputStream.use { input ->
                    val buf = ByteArray(16 * 1024)
                    while (true) {
                        val n = input.read(buf)
                        if (n < 0) break
                        out.write(buf, 0, n)
                        if (out.size() > max) throw IOException("too big")
                    }
                }
                return Page(code, out.toByteArray(), address, c.contentType.orEmpty().lowercase())
            } finally {
                c.disconnect()
            }
        }
        throw IOException("too many redirects")
    }

    /** A result of evaluateJavascript (JSON) as the text it holds. */
    fun jsText(v: String?): String = try {
        JSONTokener(v ?: "\"\"").nextValue()?.takeIf { it != JSONObject.NULL }?.toString().orEmpty()
    } catch (_: Exception) {
        ""
    }

    /** Settings for every page the app opens in Android's browser: scripts on (shops need them), the phone's files off. */
    @SuppressLint("SetJavaScriptEnabled")
    fun setUp(w: WebView, pictures: Boolean) {
        w.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            blockNetworkImage = !pictures
            allowContentAccess = false
            allowFileAccess = false
            setGeolocationEnabled(false)
            mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
            safeBrowsingEnabled = false
            mediaPlaybackRequiresUserGesture = true
        }
        CookieManager.getInstance().setAcceptCookie(true)
        // shops' "are you a person" checks come from another site
        CookieManager.getInstance().setAcceptThirdPartyCookies(w, true)
    }
}

/**
 * A copy of Android's own browser, out of sight (from Restock's StoreWeb). Bot checks turn away plain requests but let a
 * real browser through once the page's own checks have run. One page at a time; it stays on the shop's own site, and the
 * page is blanked when it's been read, so its scripts don't keep running.
 */
class HiddenBrowser private constructor(private val app: Context) {
    private val main = Handler(Looper.getMainLooper())
    private var web: WebView? = null
    @Volatile private var target = ""
    @Volatile private var status = 200
    @Volatile private var failed = false
    @Volatile private var loaded: CountDownLatch? = null

    companion object {
        @SuppressLint("StaticFieldLeak") // the application's context only
        @Volatile private var one: HiddenBrowser? = null
        fun get(c: Context): HiddenBrowser = one ?: synchronized(this) { one ?: HiddenBrowser(c.applicationContext).also { one = it } }
    }

    private fun <T> onMain(seconds: Long, job: ((T?) -> Unit) -> Unit): T? {
        val done = CountDownLatch(1)
        var out: T? = null
        main.post {
            try {
                job { out = it; done.countDown() }
            } catch (_: Throwable) {
                done.countDown()
            }
        }
        done.await(seconds, TimeUnit.SECONDS)
        return out
    }

    private fun ask(js: String): String = Reader.jsText(onMain<String>(15) { give -> web?.evaluateJavascript(js) { give(it) } ?: give(null) })

    private fun make(): Boolean = onMain<Boolean>(15) { give ->
        if (web == null) web = WebView(app).apply {
            Reader.setUp(this, pictures = false)
            measure(View.MeasureSpec.makeMeasureSpec(1080, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(2340, View.MeasureSpec.EXACTLY))
            layout(0, 0, 1080, 2340)
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean =
                    request.isForMainFrame && !Web.sameSite(target, request.url.toString())

                override fun onPageStarted(view: WebView, url: String?, favicon: android.graphics.Bitmap?) {
                    // off the site by a way that doesn't ask first
                    if (url != null && url != "about:blank" && !Web.sameSite(target, url)) {
                        failed = true
                        view.stopLoading()
                        view.loadUrl("about:blank")
                    }
                }

                override fun onReceivedHttpError(view: WebView, request: WebResourceRequest, response: WebResourceResponse) {
                    if (request.isForMainFrame) status = response.statusCode
                }

                override fun onReceivedError(view: WebView, request: WebResourceRequest, error: android.webkit.WebResourceError) {
                    if (request.isForMainFrame) failed = true
                }

                override fun onPageFinished(view: WebView, url: String?) {
                    val l = loaded
                    main.postDelayed({ l?.countDown() }, 1200)
                }

                override fun onRenderProcessGone(view: WebView, detail: android.webkit.RenderProcessGoneDetail): Boolean {
                    // the page ran Android's browser out of memory: start a new one next time, the app carries on
                    failed = true
                    web = null
                    view.destroy()
                    loaded?.countDown()
                    return true
                }
            }
        }
        give(true)
    } == true

    /** Opens [url] and reads its price. [blocked]: the plain request was turned away. */
    @Synchronized
    fun read(url: String, blocked: Boolean): Result {
        if (Looper.myLooper() == Looper.getMainLooper()) throw IllegalStateException("not on the main thread")
        try {
            if (!Reader.isPublic(url)) return Result(null, Problem.NOT_WEB)
        } catch (_: Exception) {
            return Result(null, if (blocked) Problem.BLOCKED else Problem.OFFLINE)
        }
        target = url
        status = 200
        failed = false
        val latch = CountDownLatch(1)
        loaded = latch
        if (!make()) return Result(null, if (blocked) Problem.BLOCKED else Problem.NO_PRICE)
        try {
            main.post { web?.loadUrl(url) }
            latch.await(25, TimeUnit.SECONDS)
            // a bot check usually clears itself, then opens the real page
            var words = ask(PageReader.WORDS_JS)
            var i = 0
            while (i < 12 && PageReader.looksLikeCheck(words)) {
                Thread.sleep(1000)
                words = ask(PageReader.WORDS_JS)
                i++
            }
            // until the page's prices stop changing
            var last = ""
            var steady = 0
            for (n in 0 until 14) {
                val now = ask(PageReader.SETTLE_JS)
                val has = now.split(':').take(2).any { it.isNotEmpty() && it != "0" }
                steady = if (now == last) steady + 1 else 0
                if (steady >= (if (has) 2 else 4)) break
                last = now
                Thread.sleep(700)
            }
            if (status == 404 || status == 410) return Result(null, Problem.GONE)
            if (!Web.sameSite(url, ask("location.href"))) return Result(null, if (blocked || failed) Problem.BLOCKED else Problem.NO_PRICE)
            val r = PageReader.fromPage(ask(PageReader.JS))
            // a product taken off sale sends you to a list of others: a guess from that page would be someone else's price
            val moved = ask("location.pathname").trimEnd('/').let { it.isNotEmpty() && !pathOf(url).startsWith(it) && !it.startsWith(pathOf(url)) }
            return when {
                PageReader.looksLikeCheck(ask(PageReader.WORDS_JS)) && (r == null || r.guess) -> Result(null, Problem.BLOCKED)
                r == null -> Result(null, if (status >= 400 || failed) Problem.BLOCKED else Problem.NO_PRICE)
                r.guess && moved -> Result(null, Problem.GONE)
                else -> Result(r, null)
            }
        } catch (_: InterruptedException) {
            Thread.currentThread().interrupt()
            return Result(null, Problem.OFFLINE)
        } finally {
            loaded = null
            main.post { web?.stopLoading(); web?.loadUrl("about:blank") }
        }
    }

    private fun pathOf(url: String) = url.substringAfter("://").substringAfter('/', "").substringBefore('?').trimEnd('/').let { "/$it" }
}
