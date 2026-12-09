package org.plentysoftware.pricetracker

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.net.InetAddress

class PageReaderTest {
    private fun ld(json: String) = "<html><head><title>Slim 7 Laptop | Shop</title></head><script type=\"application/ld+json\">$json</script></html>"
    private val url = "https://www.shop.com.au/products/slim-7"

    @Test fun jsonLd() {
        val r = PageReader.fromHtml(ld("""{"@type":"Product","name":"Slim 7 Laptop","image":["/i.jpg"],"offers":{"@type":"Offer","price":"1299.00","priceCurrency":"AUD","availability":"https://schema.org/InStock"}}"""), url)!!
        assertEquals(1299.0, r.price, 0.0)
        assertEquals("AUD", r.currency)
        assertEquals(true, r.inStock)
        assertEquals("Slim 7 Laptop", r.name)
        assertEquals("https://www.shop.com.au/i.jpg", r.image)
        assertNull(r.was)
    }

    @Test fun graphOffersListAndStrikethrough() {
        val r = PageReader.fromHtml(ld("""{"@graph":[{"@type":"WebPage"},{"@type":["Product"],"name":"X","offers":[{"price":0},{"price":899,"availability":"OutOfStock","priceSpecification":[{"priceType":"https://schema.org/StrikethroughPrice","price":999}]}]}]}"""), url)!!
        assertEquals(899.0, r.price, 0.0)
        assertEquals(999.0, r.was!!, 0.0)
        assertEquals(false, r.inStock)
    }

    @Test fun thisPagesProductNotARelatedOne() {
        val r = PageReader.fromHtml(ld("""[{"@type":"Product","name":"Mouse","url":"https://www.shop.com.au/products/mouse","offers":{"price":20}},{"@type":"Product","name":"Slim 7 Laptop","url":"https://www.shop.com.au/products/slim-7","offers":{"price":1299}}]"""), url)!!
        assertEquals(1299.0, r.price, 0.0)
    }

    @Test fun variantsAndAggregates() {
        assertEquals(10.0, PageReader.fromHtml(ld("""{"@type":"ProductGroup","name":"T","hasVariant":[{"@type":"Product","offers":{"price":10}}]}"""), url)!!.price, 0.0)
        assertEquals(12.0, PageReader.fromHtml(ld("""{"@type":"Product","offers":{"@type":"AggregateOffer","lowPrice":12,"highPrice":20}}"""), url)!!.price, 0.0)
        assertEquals(15.0, PageReader.fromHtml(ld("""{"@type":"Product","offers":{"@type":"AggregateOffer","offers":[{"price":15}]}}"""), url)!!.price, 0.0)
    }

    @Test fun aBrokenBlockDoesNotStopTheNext() {
        val html = "<script type='application/ld+json'>{oops</script><script type='application/ld+json'>{\"@type\":\"Product\",\"offers\":{\"price\":5}}</script>"
        assertEquals(5.0, PageReader.fromHtml(html, url)!!.price, 0.0)
    }

    @Test fun metaTags() {
        val r = PageReader.fromHtml("""<meta property="og:title" content="Kettle &amp; toaster"><meta content="79.95" property="product:price:amount"><meta property="product:price:currency" content="AUD">""", url)!!
        assertEquals(79.95, r.price, 0.0)
        assertEquals("Kettle & toaster", r.name)
        val sale = PageReader.fromHtml("""<meta property="product:price:amount" content="100"><meta property="product:sale_price:amount" content="80">""", url)!!
        assertEquals(80.0, sale.price, 0.0)
        assertEquals(100.0, sale.was!!, 0.0)
    }

    @Test fun microdata() = assertEquals(45.5, PageReader.fromHtml("<span itemprop=\"price\">$45.50</span>", url)!!.price, 0.0)

    @Test fun noPrice() {
        assertNull(PageReader.fromHtml("<html><title>Hello</title></html>", url))
        assertNull(PageReader.fromHtml(ld("""{"@type":"Product","name":"X"}"""), url))
        assertNull(PageReader.fromHtml(ld("""{"@type":"Product","offers":{"price":"0.00"}}"""), url))
    }

    @Test fun shopify() {
        val o = JSONObject("""{"title":"Jeans","price":8000,"compare_at_price":10000,"available":true,"featured_image":"//cdn.shopify.com/a.jpg","variants":[{"id":11,"price":8000,"compare_at_price":10000,"available":true},{"id":22,"price":9000,"compare_at_price":null,"available":false}]}""")
        val r = PageReader.fromShopify(o, null)!!
        assertEquals(80.0, r.price, 0.0)
        assertEquals(100.0, r.was!!, 0.0)
        assertEquals("https://cdn.shopify.com/a.jpg", r.image)
        val v = PageReader.fromShopify(o, "22")!!
        assertEquals(90.0, v.price, 0.0)
        assertNull(v.was)
        assertEquals(false, v.inStock)
    }

    @Test fun fromThePageItself() {
        val r = PageReader.fromPage("""{"price":199,"was":249,"guess":true,"name":"X"}""")!!
        assertEquals(199.0, r.price, 0.0)
        assertEquals(249.0, r.was!!, 0.0)
        assertTrue(r.guess)
        assertNull(PageReader.fromPage("{}"))
        assertNull(PageReader.fromPage(""))
    }

    @Test fun money() {
        assertEquals(1299.0, PageReader.money("$1,299")!!, 0.0)
        assertEquals(1299.5, PageReader.money("1,299.50")!!, 0.0)
        assertEquals(1299.0, PageReader.money("1.299,00 €")!!, 0.0)
        assertEquals(1299.0, PageReader.money("1 299")!!, 0.0)
        assertNull(PageReader.money("free"))
    }

    @Test fun addresses() {
        assertEquals("https://www.jbhifi.com.au/products/x?variant=1", Web.clean("http://www.JBHIFI.com.au/products/x?utm_source=a&variant=1&gclid=z#top"))
        assertEquals("https://jbhifi.com.au/products/x", Web.clean("jbhifi.com.au/products/x"))
        for (bad in listOf("", "hello", "file:///a", "content://x.y/z", "javascript:alert(1)", "intent://x.com/#Intent;end", "https://192.168.1.1/x", "https://127.0.0.1", "https://[::1]/", "https://nas.local/x", "https://user:pw@shop.com/x", "https://shop.com\\@evil.com/", "https://localhost/x", "https://nas/x"))
            assertNull(bad, Web.clean(bad))
        assertEquals(listOf("https://a.com.au/x", "https://b.com.au/y"), Web.findAll("See https://a.com.au/x, and https://b.com.au/y."))
    }

    @Test fun sameSite() {
        val a = "https://www.harveynorman.com.au/laptop"
        assertTrue(Web.sameSite(a, "https://harveynorman.com.au/other"))
        assertTrue(Web.sameSite(a, "https://m.harveynorman.com.au/x"))
        assertTrue(Web.sameSite(a, "https://api.harveynorman.com.au/x"))
        assertFalse(Web.sameSite(a, "https://harveynorman.com.au.evil.net/x"))
        assertFalse(Web.sameSite(a, "https://evil-harveynorman.com.au/x"))
        assertFalse(Web.sameSite(a, "http://www.harveynorman.com.au/x"))
        assertFalse(Web.sameSite(a, "https://com.au/x"))
    }

    @Test fun shopNames() {
        assertEquals("JB Hi-Fi", Web.shopName("https://www.jbhifi.com.au/products/x"))
        assertEquals("The Good Guys", Web.shopName("https://www.thegoodguys.com.au/x"))
        assertEquals("Acme tools", Web.shopName("https://www.acme-tools.com.au/x"))
    }

    @Test fun homeNetworkIsNeverRead() {
        fun at(ip: String): (String) -> List<InetAddress> = { listOf(InetAddress.getByName(ip)) }
        assertTrue(Reader.isPublic("https://shop.com.au/x", at("203.0.113.9")))
        assertFalse(Reader.isPublic("https://shop.com.au/x", at("192.168.1.9")))
        assertFalse(Reader.isPublic("https://shop.com.au/x", at("127.0.0.1")))
        assertFalse(Reader.isPublic("https://shop.com.au/x", at("10.0.0.1")))
        assertFalse(Reader.isPublic("https://shop.com.au/x") { emptyList() })
    }

    @Test fun botChecks() {
        assertTrue(PageReader.looksLikeCheck("Just a moment... | Checking your browser"))
        assertFalse(PageReader.looksLikeCheck("Slim 7 Laptop | Shop"))
    }
}
