package org.plentysoftware.pricetracker

import android.content.Context
import java.text.DecimalFormat
import java.text.DecimalFormatSymbols
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import java.util.Locale

/** How things are said: prices, dates, changes, problems. */
object Words {
    private val DOLLARS = setOf("AUD", "NZD", "USD", "CAD", "SGD", "HKD")

    /** "$1,299" or "$12.50": your own currency with its plain sign, another with its letters. */
    fun price(c: Context, p: Double, currency: String = ""): String {
        val mine = org.plentysoftware.theme.PlentyRegion.currencyCode(c)
        val code = currency.ifEmpty { mine }
        val sep = org.plentysoftware.theme.PlentyRegion.separators(c)
        val f = DecimalFormat(if (Math.abs(p - Math.rint(p)) < 0.005) "#,##0" else "#,##0.00", DecimalFormatSymbols(Locale.ENGLISH).apply { groupingSeparator = sep.thousands; decimalSeparator = sep.decimal })
        val n = f.format(p)
        val sign = when {
            code == mine && code in DOLLARS -> "$"
            code == "GBP" -> "£"
            code == "EUR" -> "€"
            code in DOLLARS -> "$code $"
            else -> "$code "
        }
        return sign + n
    }

    fun day(at: Long): LocalDate = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()).toLocalDate()

    fun date(c: Context, at: Long): String = try {
        day(at).format(DateTimeFormatter.ofPattern(org.plentysoftware.theme.PlentyRegion.dateFormat(c), Locale.getDefault()))
    } catch (_: Exception) {
        day(at).toString()
    }

    fun hour(c: Context, h: Int): String = java.time.LocalTime.of(h, 0).format(DateTimeFormatter.ofPattern(if (org.plentysoftware.theme.PlentyRegion.use24Hour(c)) "HH:mm" else "h:mm a", Locale.ENGLISH)).lowercase()

    fun time(c: Context, at: Long): String = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()).toLocalTime()
        .format(DateTimeFormatter.ofPattern(if (org.plentysoftware.theme.PlentyRegion.use24Hour(c)) "HH:mm" else "h:mm a", Locale.ENGLISH)).lowercase()

    /** "today, 6:02 am", "yesterday, 6:02 am", "3 Dec". */
    fun checked(c: Context, at: Long): String = when {
        at == 0L -> c.getString(R.string.pt_not_checked)
        day(at) == LocalDate.now() -> c.getString(R.string.pt_checked_today, time(c, at))
        day(at) == LocalDate.now().minusDays(1) -> c.getString(R.string.pt_checked_yesterday, time(c, at))
        else -> c.getString(R.string.pt_checked_on, date(c, at))
    }

    /** "today", "yesterday", "Monday". */
    private fun when_(c: Context, at: Long): String = when (val d = ChronoUnit.DAYS.between(day(at), LocalDate.now())) {
        0L -> c.getString(R.string.pt_today)
        1L -> c.getString(R.string.pt_yesterday)
        else -> if (d in 2..6) c.getString(R.string.pt_on_day, day(at).format(DateTimeFormatter.ofPattern("EEEE", Locale.ENGLISH))) else c.getString(R.string.pt_on_day, date(c, at))
    }

    /** "▼ $50 yesterday", "▲ $30 today". */
    fun change(c: Context, ch: Thing.Change, currency: String): String =
        c.getString(if (ch.by < 0) R.string.pt_down else R.string.pt_up, price(c, Math.abs(ch.by), currency), when_(c, ch.at))

    fun problem(c: Context, key: String): String = c.getString(when (Problem.of(key)) {
        Problem.OFFLINE -> R.string.pt_p_offline
        Problem.BLOCKED -> R.string.pt_p_blocked
        Problem.GONE -> R.string.pt_p_gone
        Problem.ODD -> R.string.pt_p_odd
        Problem.NOT_WEB -> R.string.pt_p_not_web
        else -> R.string.pt_p_no_price
    })

    /** A notification's title and words. */
    fun told(c: Context, d: Decide.Told): Pair<String, String> {
        val t = d.thing
        val l = d.link
        if (d.why.first() == Decide.Why.UNREADABLE) return c.getString(R.string.pt_n_unreadable, t.name) to c.getString(R.string.pt_n_unreadable_text, l?.shop.orEmpty())
        val cur = l?.currency.orEmpty()
        val title = if (l?.price != null) c.getString(R.string.pt_n_title, t.name, price(c, l.price, cur), l.shop) else t.name
        val parts = ArrayList<String>()
        for (w in d.why) when (w) {
            Decide.Why.BELOW -> t.alerts.below?.let { parts.add(c.getString(R.string.pt_n_below, price(c, it, cur))) }
            Decide.Why.SALE -> parts.add(l?.was?.takeIf { l.onSale }?.let { c.getString(R.string.pt_n_sale_was, price(c, it, cur)) } ?: c.getString(R.string.pt_n_sale))
            Decide.Why.LOWEST -> parts.add(c.getString(R.string.pt_n_lowest))
            Decide.Why.STOCK -> parts.add(c.getString(R.string.pt_n_stock))
            else -> {}
        }
        if (d.before != null && l?.price != null && Math.abs(l.price - d.before) > 0.004)
            parts.add(0, c.getString(if (l.price < d.before) R.string.pt_n_down else R.string.pt_n_up, price(c, Math.abs(l.price - d.before), cur)))
        return title to parts.joinToString(" ")
    }
}
