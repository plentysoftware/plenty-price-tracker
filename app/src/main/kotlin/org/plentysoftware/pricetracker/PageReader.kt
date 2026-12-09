package org.plentysoftware.pricetracker

import org.json.JSONArray
import org.json.JSONObject
import org.json.JSONTokener
import java.net.URI

/** Web addresses: which ones the app may open, and the shop's name from one. */
object Web {
    private val FIND = Regex("https?://[^\\s<>\"']+", RegexOption.IGNORE_CASE)

    /** Every web address in some text (pasted, or shared from a browser), each once. */
    fun findAll(text: String?): List<String> = FIND.findAll(text.orEmpty()).mapNotNull { clean(it.value.trimEnd('.', ',', ')', ']', ';')) }.distinct().toList()

    /**
     * A web address as it should be opened: https, with a real host, and without the tracking bits shops and ads add.
     * Null for anything else (file:, content:, javascript:, your home network, an address with a name and password in it).
     */
    fun clean(typed: String?): String? {
        var t = typed?.trim().orEmpty()
        if (t.isEmpty() || t.length > 2000 || t.any { it.code <= 0x20 || it == '\\' || it.code == 0x7f }) return null
        if (!t.contains("://")) {
            if (Regex("^[A-Za-z][A-Za-z0-9+.-]*:").containsMatchIn(t) || !t.substringBefore('/').contains('.')) return null
            t = "https://$t"
        }
        if (t.startsWith("http://", true)) t = "https://" + t.substring(7)
        if (!t.startsWith("https://", true)) return null
        val fixed = t.substringBefore('#').replace("|", "%7C").replace("{", "%7B").replace("}", "%7D").replace("^", "%5E").replace("[", "%5B").replace("]", "%5D")
        val u = try {
            URI(fixed)
        } catch (_: Exception) {
            return null
        }
        val host = u.host?.lowercase()?.trimEnd('.') ?: return null
        if (u.rawUserInfo != null || !host.contains('.') || isPrivateName(host)) return null
        val query = u.rawQuery?.split('&')?.filter { q -> val k = q.substringBefore('=').lowercase(); !k.startsWith("utm_") && k !in TRACKING }?.joinToString("&")
        return "https://" + host + (if (u.port > 0 && u.port != 443) ":${u.port}" else "") + u.rawPath.orEmpty().ifEmpty { "/" } + if (query.isNullOrEmpty()) "" else "?$query"
    }

    private val TRACKING = setOf("gclid", "fbclid", "gad_source", "gbraid", "wbraid", "msclkid", "srsltid", "mc_cid", "mc_eid", "igshid", "_ga", "ref_src")

    /** A name or number that's on your own network, not out on the internet. */
    fun isPrivateName(host: String): Boolean {
        val h = host.trim('[', ']').lowercase().trimEnd('.')
        // a bare number is never a shop
        if (h.matches(Regex("[0-9.]+")) || h.contains(':')) return true
        return h == "localhost" || listOf(".local", ".lan", ".internal", ".home", ".home.arpa", ".localhost").any { h.endsWith(it) }
    }

    fun host(url: String): String = try {
        URI(url).host?.lowercase()?.trimEnd('.').orEmpty()
    } catch (_: Exception) {
        ""
    }

    /** A host without its "www." or "m.". */
    fun site(url: String): String = host(url).removePrefix("www.").removePrefix("m.").removePrefix("mobile.").removePrefix("shop.")

    /** Whether [to] is a page on the same shop's site as [from] (its own name, or one under it). */
    fun sameSite(from: String, to: String): Boolean {
        if (!to.startsWith("https://", true)) return false
        val a = site(from)
        val b = site(to)
        return a.isNotEmpty() && (b == a || b.endsWith(".$a") || a.endsWith(".$b") && b.count { it == '.' } >= 1 && b.length > 6)
    }

    private val NAMES = mapOf(
        "jbhifi.com.au" to "JB Hi-Fi", "harveynorman.com.au" to "Harvey Norman", "thegoodguys.com.au" to "The Good Guys", "officeworks.com.au" to "Officeworks",
        "binglee.com.au" to "Bing Lee", "bigw.com.au" to "Big W", "kmart.com.au" to "Kmart", "target.com.au" to "Target", "bunnings.com.au" to "Bunnings",
        "amazon.com.au" to "Amazon", "ebay.com.au" to "eBay", "appliancesonline.com.au" to "Appliances Online", "costco.com.au" to "Costco", "myer.com.au" to "Myer",
        "davidjones.com" to "David Jones", "kogan.com" to "Kogan", "catch.com.au" to "Catch", "supercheapauto.com.au" to "Supercheap Auto", "repco.com.au" to "Repco",
        "bcf.com.au" to "BCF", "anacondastores.com" to "Anaconda", "rebelsport.com.au" to "Rebel", "babybunting.com.au" to "Baby Bunting", "ikea.com" to "IKEA",
        "mwave.com.au" to "Mwave", "scorptec.com.au" to "Scorptec", "centrecom.com.au" to "Centre Com", "pccasegear.com" to "PC Case Gear", "umart.com.au" to "Umart",
        "peteralexander.com.au" to "Peter Alexander", "justjeans.com.au" to "Just Jeans", "4wdsupacentre.com.au" to "Kings", "totaltools.com.au" to "Total Tools",
        "sydneytools.com.au" to "Sydney Tools", "mitre10.com.au" to "Mitre 10", "chemistwarehouse.com.au" to "Chemist Warehouse", "theiconic.com.au" to "The Iconic",
        "samsung.com" to "Samsung", "apple.com" to "Apple", "lenovo.com" to "Lenovo", "dell.com" to "Dell",
    )

    /** The shop's name: the usual one for a shop we know, otherwise from its address ("acme.com.au" is Acme). */
    fun shopName(url: String): String {
        val s = site(url)
        NAMES.entries.firstOrNull { s == it.key || s.endsWith("." + it.key) }?.let { return it.value }
        val parts = s.split('.')
        val name = parts.firstOrNull { it.length > 2 && it !in setOf("www", "store", "shop", "com", "net", "org") } ?: s
        return name.replace('-', ' ').replaceFirstChar { it.titlecase() }.take(60)
    }
}

/**
 * Reads the price off a shop's product page. Most shops describe their products for search engines in the schema.org
 * Product format (JSON-LD), or with price tags in the page's head, or with microdata; this reads all three. From
 * Restock's price reader and Plenty Warranty's Find my product.
 */
object PageReader {
    private val LD = Regex("<script[^>]*type\\s*=\\s*[\"']?application/ld\\+json[\"']?[^>]*>(.*?)</script>", setOf(RegexOption.DOT_MATCHES_ALL, RegexOption.IGNORE_CASE))

    fun fromHtml(html: String, pageUrl: String): Reading? {
        val meta = metaTags(html)
        fun m(vararg keys: String) = keys.firstNotNullOfOrNull { k -> meta[k]?.takeIf { it.isNotBlank() } }.orEmpty()
        val title = clean(m("og:title", "twitter:title")).ifEmpty { clean(Regex("<title[^>]*>(.*?)</title>", setOf(RegexOption.DOT_MATCHES_ALL, RegexOption.IGNORE_CASE)).find(html)?.groupValues?.get(1).orEmpty()).substringBefore(" | ") }
        val image = m("og:image:secure_url", "og:image")
        val products = ArrayList<JSONObject>()
        for (s in LD.findAll(html)) try {
            collect(JSONTokener(s.groupValues[1].trim().removePrefix("<!--").removeSuffix("-->").trim()).nextValue(), products, 0)
        } catch (_: Exception) {
            // a broken block: try the next
        }
        // the product itself, not one of the "you may also like" ones: the one naming this page, or whose name is in its title
        val ranked = products.sortedByDescending { p ->
            val path = pageUrl.substringBefore('?').substringAfter("://").substringAfter('/').trimEnd('/')
            val own = listOf(p.optString("url"), p.optString("@id"), offerOf(p)?.optString("url").orEmpty()).any { path.length > 3 && it.contains(path) }
            val named = text(p.opt("name")).let { it.isNotBlank() && title.contains(clean(it), true) }
            (if (own) 2 else 0) + (if (named) 1 else 0)
        }
        for (p in ranked) fromProduct(p)?.let { r ->
            return r.copy(name = r.name.ifEmpty { title }, image = resolve(pageUrl, r.image.ifEmpty { image }), was = r.was ?: money(m("product:original_price:amount"))?.takeIf { it > r.price })
        }
        val sale = money(m("product:sale_price:amount"))
        val full = money(m("product:price:amount", "og:price:amount", "price")) ?: money(micro(html, "price"))
        val price = sale ?: full ?: return null
        if (price <= 0) return null
        return Reading(
            price = price, was = full?.takeIf { it > price },
            inStock = stock(m("product:availability", "og:availability").ifEmpty { micro(html, "availability") }),
            name = title, image = resolve(pageUrl, image),
            currency = code(m("product:price:currency", "og:price:currency").ifEmpty { micro(html, "priceCurrency") }),
        )
    }

    private fun collect(v: Any?, out: MutableList<JSONObject>, depth: Int) {
        if (depth > 8) return
        when (v) {
            is JSONArray -> for (i in 0 until v.length()) collect(v.opt(i), out, depth + 1)
            is JSONObject -> {
                if (isType(v, "Product") || isType(v, "ProductGroup") || isType(v, "IndividualProduct")) out.add(v)
                collect(v.opt("@graph"), out, depth + 1)
                collect(v.opt("mainEntity"), out, depth + 1)
                if (isType(v, "ProductGroup") && v.opt("offers") == null) collect(v.opt("hasVariant"), out, depth + 1)
            }
        }
    }

    private fun isType(o: JSONObject, type: String): Boolean = when (val t = o.opt("@type")) {
        is JSONArray -> (0 until t.length()).any { t.optString(it).substringAfterLast('/').equals(type, true) }
        is String -> t.substringAfterLast('/').equals(type, true)
        else -> false
    }

    private fun offerOf(p: JSONObject): JSONObject? {
        fun pick(v: Any?): JSONObject? = when (v) {
            is JSONArray -> {
                val all = (0 until v.length()).mapNotNull { pick(v.opt(it)) }
                all.firstOrNull { priceOf(it) != null } ?: all.firstOrNull()
            }
            is JSONObject -> if (priceOf(v) == null && v.opt("offers") != null) pick(v.opt("offers")) else v
            else -> null
        }
        return pick(p.opt("offers"))
    }

    /** schema.org's price types that are a "was" price, not what you'd pay. */
    private val WAS = Regex("Strikethrough|ListPrice|SRP|MSRP|RegularPrice", RegexOption.IGNORE_CASE)

    private fun specs(o: JSONObject): List<JSONObject> = when (val s = o.opt("priceSpecification")) {
        is JSONArray -> s.objects()
        is JSONObject -> listOf(s)
        else -> emptyList()
    }

    private fun priceOf(o: JSONObject): Double? = money(o.opt("price"))?.takeIf { it > 0 } ?: money(o.opt("lowPrice"))?.takeIf { it > 0 }
        ?: specs(o).filter { !WAS.containsMatchIn(it.optString("priceType")) }.firstNotNullOfOrNull { money(it.opt("price")) }?.takeIf { it > 0 }

    private fun fromProduct(p: JSONObject): Reading? {
        val o = offerOf(p) ?: return null
        val price = priceOf(o) ?: return null
        val was = specs(o).filter { WAS.containsMatchIn(it.optString("priceType")) }.mapNotNull { money(it.opt("price")) }.firstOrNull { it > price }
        return Reading(
            price = price, was = was, inStock = stock(o.optString("availability")),
            name = clean(text(p.opt("name"))).take(200), image = imageOf(p.opt("image")),
            currency = code(o.optString("priceCurrency").ifEmpty { specs(o).firstOrNull()?.optString("priceCurrency").orEmpty() }),
        )
    }

    /** Shopify's own product data ("/products/x.js"): prices in cents. [variant]: the one in the link, if it named one. */
    fun fromShopify(o: JSONObject, variant: String?): Reading? {
        val v = o.optJSONArray("variants").objects().firstOrNull { variant != null && it.opt("id")?.toString() == variant } ?: o
        val cents = v.optDouble("price", Double.NaN).takeIf { !it.isNaN() && it > 0 } ?: return null
        val was = v.optDouble("compare_at_price", Double.NaN).takeIf { !it.isNaN() && it > cents }
        val image = o.optString("featured_image").let { if (it.startsWith("//")) "https:$it" else it }
        return Reading(cents / 100, was?.div(100), if (v.has("available")) v.optBoolean("available") else null, clean(o.optString("title")).take(200), image)
    }

    /** What [JS] found on a page in the hidden browser. */
    fun fromPage(json: String?): Reading? = try {
        val o = JSONObject(json ?: "{}")
        money(o.opt("price"))?.takeIf { it > 0 }?.let { p ->
            Reading(p, money(o.opt("was"))?.takeIf { it > p }, if (o.has("inStock")) o.optBoolean("inStock") else null, clean(o.optString("name")).take(200),
                o.optString("image").takeIf { it.startsWith("https://") }.orEmpty(), code(o.optString("currency")), o.optBoolean("guess"))
        }
    } catch (_: Exception) {
        null
    }

    private fun stock(s: String): Boolean? = when {
        Regex("OutOfStock|out of stock|SoldOut|Discontinued|\\boos\\b", RegexOption.IGNORE_CASE).containsMatchIn(s) -> false
        Regex("InStock|in stock|Limited|OnlineOnly|PreOrder", RegexOption.IGNORE_CASE).containsMatchIn(s) -> true
        else -> null
    }

    private fun code(s: String) = s.trim().uppercase().takeIf { it.matches(Regex("[A-Z]{3}")) }.orEmpty()

    private fun text(v: Any?): String = when (v) {
        is String -> v
        is JSONObject -> v.optString("name").ifEmpty { v.optString("@value") }
        is JSONArray -> (0 until v.length()).map { text(v.opt(it)) }.firstOrNull { it.isNotBlank() }.orEmpty()
        else -> ""
    }

    private fun imageOf(v: Any?): String = when (v) {
        is String -> v
        is JSONObject -> v.optString("url").ifEmpty { v.optString("contentUrl") }
        is JSONArray -> (0 until v.length()).map { imageOf(v.opt(it)) }.firstOrNull { it.isNotBlank() }.orEmpty()
        else -> ""
    }

    /** A price as written: 1299, "1299.00", "$1,299", "1.299,00 €". */
    fun money(v: Any?): Double? {
        if (v is Number) return v.toDouble().takeIf { !it.isNaN() && !it.isInfinite() }
        val s = (v as? String)?.trim().orEmpty()
        val d = Regex("[0-9][0-9.,]*").find(s.replace(Regex("(?<=[0-9])\\s(?=[0-9]{3})"), ""))?.value ?: return null
        val n = when {
            d.contains(',') && d.contains('.') -> if (d.lastIndexOf(',') > d.lastIndexOf('.')) d.replace(".", "").replace(',', '.') else d.replace(",", "")
            d.contains(',') -> if (Regex(",\\d{1,2}$").containsMatchIn(d)) d.replace(',', '.') else d.replace(",", "")
            else -> d
        }
        return n.trimEnd('.').toDoubleOrNull()
    }

    private fun metaTags(html: String): Map<String, String> {
        val out = LinkedHashMap<String, String>()
        for (tag in Regex("<meta\\s[^>]*>", RegexOption.IGNORE_CASE).findAll(html)) {
            fun attr(n: String) = Regex("\\b$n\\s*=\\s*(\"([^\"]*)\"|'([^']*)')", RegexOption.IGNORE_CASE).find(tag.value)?.let { it.groupValues[2].ifEmpty { it.groupValues[3] } }
            val key = (attr("property") ?: attr("name") ?: attr("itemprop"))?.lowercase() ?: continue
            val value = attr("content") ?: continue
            if (key !in out) out[key] = decode(value)
        }
        return out
    }

    private fun micro(html: String, prop: String): String {
        val tag = Regex("<[a-z0-9]+[^>]*\\bitemprop\\s*=\\s*[\"']$prop[\"'][^>]*>", RegexOption.IGNORE_CASE).find(html) ?: return ""
        Regex("\\b(?:content|href)\\s*=\\s*[\"']([^\"']*)[\"']", RegexOption.IGNORE_CASE).find(tag.value)?.let { return decode(it.groupValues[1]) }
        return decode(html.substring(tag.range.last + 1).take(200).substringBefore('<')).trim()
    }

    private fun resolve(base: String, href: String): String {
        if (href.isEmpty()) return ""
        return Web.clean(try {
            URI(base).resolve(decode(href).trim().replace(" ", "%20")).toString()
        } catch (_: Exception) {
            href
        }).orEmpty()
    }

    fun clean(s: String): String = decode(s).replace(Regex("<[^>]+>"), " ").replace(Regex("\\s+"), " ").trim()

    private val ENTITIES = mapOf("amp" to "&", "lt" to "<", "gt" to ">", "quot" to "\"", "apos" to "'", "nbsp" to " ", "ndash" to "–", "mdash" to "—", "rsquo" to "’", "reg" to "®", "trade" to "™")

    private fun decode(s: String): String = if (!s.contains('&')) s else Regex("&(#x[0-9a-fA-F]{1,6}|#\\d{1,7}|[a-zA-Z]+);").replace(s) { m ->
        val e = m.groupValues[1]
        val n = if (e.startsWith("#x")) e.substring(2).toIntOrNull(16) else if (e.startsWith("#")) e.substring(1).toIntOrNull() else null
        if (n != null && n in 1..0x10FFFF) String(Character.toChars(n)) else ENTITIES[e.lowercase()] ?: m.value
    }

    /** The holding pages shops' bot checks show. */
    fun looksLikeCheck(words: String?): Boolean {
        val t = words?.lowercase() ?: return false
        return listOf("just a moment", "checking your browser", "verify you are human", "are you a robot", "pardon our interruption", "please wait while we", "enable javascript and cookies", "request unsuccessful", "access denied", "press & hold")
            .any { t.contains(it) }
    }

    /** The page's title and first words (for [looksLikeCheck]). */
    const val WORDS_JS = "(function(){return (document.title||'')+' | '+(document.body?document.body.innerText.slice(0,500):'');})()"

    /** How much price there is on the page so far, to tell when it has stopped drawing. */
    const val SETTLE_JS = "(function(){var t=document.body?document.body.innerText:'';var m=t.match(/\\$\\s?\\d/g);return (m?m.length:0)+':'+document.querySelectorAll('script[type=\"application/ld+json\"]').length+':'+t.length;})()"

    /**
     * Reads the price in the page itself: the search-engine data, then price tags, then the most prominent price on the
     * page (marked as a guess). A "was" price only counts near the price itself, so a special on something else on the
     * page isn't taken for this one's.
     */
    val JS = """
(function(){
function num(v){if(v==null)return null;if(typeof v==='object')return num(v.value||v.price||v.amount);var m=String(v).replace(/,(?=\d{3})/g,'').match(/\d+(\.\d+)?/);if(!m)return null;var n=parseFloat(m[0]);return isFinite(n)&&n>0?n:null;}
var out={},title=(document.title||'').toLowerCase(),path=location.pathname.replace(/\/$/,''),found=[];
function visit(o,d){if(!o||d>7)return;if(Array.isArray(o)){o.forEach(function(x){visit(x,d+1)});return;}if(typeof o!=='object')return;
var t=[].concat(o['@type']||[]);if(t.indexOf('Product')>=0||t.indexOf('ProductGroup')>=0){var of=o.offers;while(of&&!Array.isArray(of)&&!of.price&&!of.lowPrice&&!of.priceSpecification&&of.offers)of=of.offers;if(Array.isArray(of))of=of.filter(function(x){return x&&(num(x.price)||num(x.lowPrice))})[0]||of[0];
if(of){var sp=[].concat(of.priceSpecification||[]),p=num(of.price)||num(of.lowPrice),w=null;sp.forEach(function(s){var st=/Strikethrough|ListPrice|SRP|Regular/i.test(String(s&&s.priceType||''));var v=num(s&&s.price);if(st&&v)w=v;else if(!p&&v)p=v;});
if(p){var im=o.image;if(Array.isArray(im))im=im[0];if(im&&typeof im==='object')im=im.url||im.contentUrl;var a=String(of.availability||''),r={price:p,name:String(o.name||''),image:im||'',currency:of.priceCurrency||''};if(w&&w>p)r.was=w;if(/OutOfStock|SoldOut|Discontinued/i.test(a))r.inStock=false;else if(/InStock|Limited|OnlineOnly|PreOrder/i.test(a))r.inStock=true;
var s=0;if(r.name&&title.indexOf(r.name.toLowerCase())>=0)s+=1;if(path.length>3&&(String(o.url||'')+String(of.url||'')+String(o['@id']||'')).indexOf(path)>=0)s+=2;found.push([s,r]);}}
if(!o.offers&&o.hasVariant)visit(o.hasVariant,d+1);}
if(o['@graph'])visit(o['@graph'],d+1);if(o.mainEntity)visit(o.mainEntity,d+1);}
[].forEach.call(document.querySelectorAll('script[type="application/ld+json"]'),function(b){try{visit(JSON.parse(b.textContent),0)}catch(e){}});
found.sort(function(a,b){return b[0]-a[0]});if(found.length)out=found[0][1];
if(!out.price){var m=document.querySelector('meta[property="product:price:amount"],meta[property="og:price:amount"],meta[itemprop="price"]');if(m)out.price=num(m.getAttribute('content'));}
if(!out.price){var ip=document.querySelector('[itemprop="price"]');if(ip)out.price=num(ip.getAttribute('content')||ip.textContent);}
function seen(e){var r=e.getBoundingClientRect(),c=getComputedStyle(e);return r.width>0&&r.height>0&&c.visibility!=='hidden'&&c.display!=='none';}
var OLD='s,del,strike,[class*="was-" i],[class*="-was" i],[class*="waspr" i],[class*="old-p" i],[class*="-old" i],[class*="oldpr" i],[class*="strike" i],[class*="rrp" i]',box=null,best=0;
[].forEach.call(document.querySelectorAll('[class*="price" i],[data-testid*="price" i],[id*="price" i]'),function(e){
var x=(e.textContent||'').trim();if(x.length>40||!/\$\s?\d/.test(x)||e.closest(OLD)||!seen(e))return;var v=num(x.match(/\$\s?([\d,]+(\.\d{1,2})?)/)[1]);if(!v)return;
if(out.price&&!out.guess){if(!box&&Math.abs(v-out.price)<0.01)box=e;return;}
var r=e.getBoundingClientRect(),size=parseFloat(getComputedStyle(e).fontSize)||0,top=r.top+window.scrollY,score=size-(top>1500?20:0);if(score>best){best=score;out.price=v;out.guess=true;box=e;}});
if(out.price&&!out.was&&box){var up=box;for(var i=0;i<3&&up.parentElement;i++){up=up.parentElement;if((up.textContent||'').length>400)break;var w=up.querySelector(OLD);if(w){var wm=(w.textContent||'').match(/\$\s?([\d,]+(\.\d{1,2})?)/);var wv=wm&&num(wm[1]);if(wv&&wv>out.price&&wv<out.price*5){out.was=wv;break;}}}}
if(!out.name){var h=document.querySelector('h1');if(h)out.name=h.textContent.trim();}
if(!out.image){var og=document.querySelector('meta[property="og:image"]');if(og)out.image=og.getAttribute('content');}
if(out.image&&String(out.image).indexOf('//')===0)out.image='https:'+out.image;
return JSON.stringify(out);})()
""".trim().replace("\n", "")
}
