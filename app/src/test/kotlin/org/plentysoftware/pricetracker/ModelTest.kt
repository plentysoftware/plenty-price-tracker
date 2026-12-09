package org.plentysoftware.pricetracker

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ModelTest {
    private val day = Thing.DAY
    private fun link(id: String, vararg prices: Pair<Long, Double>) = Link(id = id, url = "https://$id.com.au/p", shop = id, price = prices.lastOrNull()?.second, history = prices.map { Point(it.first, it.second) })
    private fun thing(vararg l: Link, alerts: Alerts = Alerts(sale = false, any = false, lowest = false)) = Thing(id = "t", name = "Laptop", links = l.toList(), alerts = alerts)

    @Test fun bestIsTheCheapestInStock() {
        val a = link("a", 1L to 100.0)
        val b = link("b", 1L to 90.0)
        assertEquals("b", thing(a, b).best()?.id)
        assertEquals("a", thing(a, b.copy(inStock = false)).best()?.id)
        assertEquals("b", thing(a.copy(inStock = false), b.copy(inStock = false)).best()?.id)
        assertNull(thing().best())
    }

    @Test fun anotherCurrencyIsNotCompared() = assertEquals("a", thing(link("a", 1L to 100.0).copy(currency = "AUD"), link("b", 1L to 60.0).copy(currency = "USD")).best()?.id)

    @Test fun lastChangeIgnoresANewShop() {
        val now = 100 * day
        val t = thing(link("a", 90 * day to 100.0), link("b", 99 * day to 80.0))
        assertNull(t.lastChange(now))
        val u = thing(link("a", 90 * day to 100.0, 99 * day to 70.0), link("b", 95 * day to 80.0))
        assertEquals(Thing.Change(99 * day, -10.0), u.lastChange(now))
        // the dearer shop moving isn't a change in the best price
        assertNull(thing(link("a", 90 * day to 100.0, 99 * day to 95.0), link("b", 90 * day to 80.0)).lastChange(now))
        // too long ago
        assertNull(thing(link("a", 80 * day to 100.0, 85 * day to 70.0)).lastChange(now))
    }

    @Test fun historyKeepsOnlyChanges() {
        var l = link("a")
        l = l.read(Reading(100.0), 1).read(Reading(100.0), 2).read(Reading(90.0), 3)
        assertEquals(listOf(Point(1, 100.0), Point(3, 90.0)), l.history)
    }

    @Test fun aWildPriceWaitsForASecondLook() {
        val l = link("a", 1L to 1000.0)
        val once = l.read(Reading(10.0), 2)
        assertEquals(1000.0, once.price!!, 0.0)
        assertEquals(Problem.ODD.key, once.problem)
        val twice = once.read(Reading(10.0), 3)
        assertEquals(10.0, twice.price!!, 0.0)
        assertEquals("", twice.problem)
        assertEquals(1000.0, once.read(Reading(1000.0), 3).price!!, 0.0)
    }

    @Test fun offlineIsNotTheShopsFault() {
        val l = link("a", 1L to 5.0)
        assertEquals(0, l.failed(Problem.OFFLINE, 9).fails)
        assertEquals(1, l.failed(Problem.BLOCKED, 9).fails)
        assertEquals(0, l.failed(Problem.BLOCKED, 9).read(Reading(5.0), 10).fails)
    }

    @Test fun below() {
        val a = Alerts(below = 95.0, sale = false, any = false, lowest = false)
        val b = thing(link("a", 1L to 100.0), alerts = a)
        fun at(p: Double) = thing(link("a", 1L to 100.0, 2L to p), alerts = a)
        assertEquals(listOf(Decide.Why.BELOW), Decide.about(b, at(95.0), true)?.why)
        assertNull(Decide.about(b, at(96.0), true))
        // said once, not every day it stays there
        assertNull(Decide.about(at(95.0), at(94.0), true))
    }

    @Test fun anyChange() {
        val a = Alerts(sale = false, any = true, lowest = false)
        val b = thing(link("a", 1L to 100.0), alerts = a)
        assertEquals(listOf(Decide.Why.UP), Decide.about(b, thing(link("a", 1L to 100.0, 2L to 110.0), alerts = a), true)?.why)
        assertEquals(listOf(Decide.Why.DOWN), Decide.about(b, thing(link("a", 1L to 100.0, 2L to 90.0), alerts = a), true)?.why)
        assertNull(Decide.about(b, b, true))
        // the first price isn't a change
        assertNull(Decide.about(thing(link("a"), alerts = a), b, true))
        assertNull(Decide.about(b, thing(link("a", 1L to 100.0, 2L to 90.0), alerts = a).copy(archived = Thing.STOPPED), true))
    }

    @Test fun saleLowestAndStock() {
        val a = Alerts(sale = true, any = false, lowest = true, stock = true)
        val b = thing(link("a", 1L to 100.0).copy(inStock = false), alerts = a)
        val c = thing(link("a", 1L to 100.0, 2L to 80.0).copy(was = 100.0, inStock = true), alerts = a)
        assertEquals(listOf(Decide.Why.SALE, Decide.Why.LOWEST, Decide.Why.STOCK), Decide.about(b, c, true)?.why)
        assertNull(Decide.about(c, c, true))
    }

    @Test fun unreadableIsSaidOnce() {
        fun t(n: Int) = thing(link("a", 1L to 5.0).copy(fails = n, problem = "blocked"))
        assertEquals(listOf(Decide.Why.UNREADABLE), Decide.about(t(2), t(3), true)?.why)
        assertNull(Decide.about(t(3), t(4), true))
        assertNull(Decide.about(t(2), t(3), false))
    }

    @Test fun roundTrip() {
        val t = thing(link("a", 5L to 100.0, 9L to 90.0).copy(was = 100.0, inStock = true, currency = "AUD", checked = 9, problem = "blocked", fails = 2), alerts = Alerts(below = 50.0))
        assertEquals(t, Thing.fromJson(JSONObject(t.toJson().toString())))
        val sent = Thing.fromJson(JSONObject(t.data().toString()))
        assertEquals(0L, sent.links[0].checked)
        assertEquals(t.links[0].history, sent.links[0].history)
    }

    @Test fun aBadFileCannotSlipInOtherAddresses() {
        val o = JSONObject("""{"name":"x","links":[{"url":"file:///etc/passwd"},{"url":"javascript:alert(1)"},{"url":"https://192.168.1.1/"},{"url":"https://shop.com.au/p","price":-4,"history":[[1,-2],["x"],[5,10]]}],"image":"content://x"}""")
        val t = Thing.fromJson(o)
        assertEquals(listOf("https://shop.com.au/p"), t.links.map { it.url })
        assertNull(t.links[0].price)
        assertEquals(listOf(Point(5, 10.0)), t.links[0].history)
        assertEquals("", t.image)
    }

    @Test fun historiesFromTwoPhonesMerge() {
        val mine = listOf(Point(1, 100.0), Point(5, 90.0))
        val theirs = listOf(Point(1, 100.0), Point(6, 90.0), Point(9, 80.0))
        assertEquals(listOf(Point(1, 100.0), Point(5, 90.0), Point(9, 80.0)), Link.merge(mine, theirs))
    }

    @Test fun takeInKeepsThisPhonesNotes() {
        val mine = thing(link("a", 1L to 100.0).copy(checked = 7, problem = "blocked", fails = 3))
        val same = mine.takeIn(thing(link("a", 1L to 100.0)).copy(name = "New name"))
        assertEquals("New name", same.name)
        assertEquals(3, same.links[0].fails)
        val newer = mine.takeIn(thing(link("a", 1L to 100.0, 8L to 80.0)))
        assertEquals("", newer.links[0].problem)
    }

    @Test fun savedIsFromWhenYouStarted() {
        val t = thing(link("a", 1L to 200.0, 9 * day to 150.0)).copy(archived = Thing.BOUGHT, paid = 140.0)
        assertEquals(60.0, t.saved()!!, 0.001)
        assertNull(t.copy(paid = 250.0).saved())
    }

    @Test fun quietTime() {
        assertTrue(isQuiet(22, 21, 7))
        assertTrue(isQuiet(3, 21, 7))
        assertFalse(isQuiet(7, 21, 7))
        assertFalse(isQuiet(12, 21, 7))
        assertTrue(isQuiet(13, 12, 14))
        assertFalse(isQuiet(5, 5, 5))
    }

    @Test fun sendToSomeone() {
        val t = thing(link("a", 1L to 100.0))
        val got = TrackerData.fromSent(TrackerData.sendText(t))
        assertNotNull(got)
        assertEquals("Laptop", got!!.name)
        assertEquals(t.links[0].url, got.links[0].url)
        assertTrue(got.links[0].history.isEmpty())
        assertNull(TrackerData.fromSent("PLENTYPRICE1:nonsense"))
    }

    @Test fun spreadsheetCellsAreSafe() {
        val csv = TrackerData.csv(listOf(thing(link("a", 1L to 100.0)).copy(name = "=1+1, \"x\"")))
        assertTrue(csv, csv.contains("\"'=1+1, \"\"x\"\"\",a,"))
    }

    @Test fun backupsAreRecognised() {
        assertNull(TrackerData.parse("{}"))
        assertNull(TrackerData.parse("nope"))
        assertEquals(1, TrackerData.parse("""{"app":"pricetracker","things":[{"name":"x"}]}""")?.size)
    }
}
