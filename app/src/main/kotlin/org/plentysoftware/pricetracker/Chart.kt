package org.plentysoftware.pricetracker

import android.content.Context
import android.graphics.Canvas
import android.graphics.DashPathEffect
import android.graphics.Paint
import android.graphics.Path
import android.view.View
import org.fossify.commons.extensions.getProperTextColor
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyUi

/** The price at each shop over time, one stepped line each, with the person's own price as a dashed line. */
class ChartView(context: Context, private val thing: Thing, private val from: Long) : View(context) {
    private val d = resources.displayMetrics.density
    private val ink = context.getProperTextColor()
    private val card = PlentyUi.cardColor(context)
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeWidth = 3 * d; strokeJoin = Paint.Join.ROUND; strokeCap = Paint.Cap.ROUND }
    private val grid = Paint().apply { color = PlentyTheme.mix(ink, card, 0.85f); strokeWidth = d }
    private val words = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = PlentyTheme.readableHint(ink, card); textSize = 12 * resources.displayMetrics.scaledDensity }
    private val now = System.currentTimeMillis()

    /** Each shop's points from [from] on (starting with the price it had then). */
    private val lines: List<Pair<Int, List<Point>>> = thing.links.mapIndexedNotNull { i, l ->
        val start = l.priceAt(from)?.let { listOf(Point(from, it)) }.orEmpty()
        val pts = start + l.history.filter { it.at > from }
        if (pts.isEmpty()) null else i to pts
    }

    private val target = thing.alerts.below
    private val low: Double
    private val high: Double

    init {
        val all = lines.flatMap { it.second.map { p -> p.price } }
        val a = all.minOrNull() ?: 0.0
        val b = all.maxOrNull() ?: 1.0
        // your price is drawn when it's not so far off that it would squash the lines
        val lo = if (target != null && target < a && target > a - maxOf((b - a) * 1.5, a * 0.2)) target else a
        val pad = maxOf((b - lo) * 0.1, b * 0.01)
        low = lo - pad
        high = b + pad
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_YES
        contentDescription = context.getString(R.string.pt_chart, thing.name) + " " + thing.links.filter { it.price != null }.joinToString(", ") { it.shop + " " + Words.price(context, it.price!!, it.currency) }
    }

    override fun onDraw(c: Canvas) {
        super.onDraw(c)
        if (lines.isEmpty()) return
        val cur = thing.best()?.currency.orEmpty()
        val marks = listOf(high, (high + low) / 2, low).map { Words.price(context, Math.round(it).toDouble(), cur) }
        val right = marks.maxOf { words.measureText(it) } + 10 * d
        val w = width - right - 6 * d
        val top = 8 * d
        val h = height - top - 22 * d
        val start = maxOf(from, lines.minOf { it.second.first().at })
        val span = maxOf(now - start, 1L).toFloat()
        fun x(at: Long) = 3 * d + ((at - start) / span).coerceIn(0f, 1f) * (w - 3 * d)
        fun y(p: Double) = top + ((high - p) / (high - low)).toFloat() * h
        for ((i, p) in listOf(high, (high + low) / 2, low).withIndex()) {
            c.drawLine(0f, y(p), w, y(p), grid)
            c.drawText(marks[i], w + 10 * d, y(p) + words.textSize / 3, words)
        }
        if (target != null && target in low..high) {
            val dash = Paint(words).apply { style = Paint.Style.STROKE; strokeWidth = 1.5f * d; pathEffect = DashPathEffect(floatArrayOf(5 * d, 4 * d), 0f) }
            c.drawLine(0f, y(target), w, y(target), dash)
        }
        for ((i, pts) in lines) {
            val path = Path()
            path.moveTo(x(pts.first().at), y(pts.first().price))
            for (p in pts.drop(1)) {
                path.lineTo(x(p.at), path.lastY(pts, p, ::y))
                path.lineTo(x(p.at), y(p.price))
            }
            path.lineTo(x(now), y(pts.last().price))
            line.color = colour(context, i)
            c.drawPath(path, line)
            c.drawCircle(x(now), y(pts.last().price), 5 * d, Paint(line).apply { style = Paint.Style.FILL })
        }
        c.drawText(Words.date(context, start), 0f, height - 4 * d, words)
        val today = context.getString(R.string.pt_now)
        c.drawText(today, w - words.measureText(today), height - 4 * d, words)
    }

    /** A step: along at the price before [p]. */
    private fun Path.lastY(pts: List<Point>, p: Point, y: (Double) -> Float): Float = y(pts[pts.indexOf(p) - 1].price)

    companion object {
        private val COLOURS = intArrayOf(0xFF0A7A74.toInt(), 0xFFB4530A.toInt(), 0xFF6B5BD2.toInt(), 0xFF1D5FA6.toInt(), 0xFFB0256B.toInt(), 0xFF5E6B14.toInt())

        /** A shop's colour: told apart, and readable on the card in light and dark. */
        fun colour(c: Context, i: Int) = PlentyTheme.readableAccent(COLOURS[i % COLOURS.size], PlentyUi.cardColor(c), false)
    }
}
