package org.plentysoftware.pricetracker

import android.app.Activity
import android.content.Context
import android.graphics.BitmapFactory
import android.graphics.Typeface
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.view.ViewCompat
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.getProperPrimaryColor
import org.fossify.commons.extensions.getProperTextColor
import org.fossify.commons.views.MyMaterialSwitch
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyUi

/** Small pieces of screen every Plenty Price Tracker screen uses (the same look as the other Plenty apps). */
object Bits {
    fun dp(c: Context, v: Int) = PlentyUi.dp(c, v)

    fun label(c: Context, text: String) = PlentyUi.text(c, text.uppercase(), 0.72f, bold = true).apply {
        alpha = 0.75f
        letterSpacing = 0.06f
        setPadding(dp(c, 6), dp(c, 18), 0, dp(c, 6))
        contentDescription = text
        ViewCompat.setAccessibilityHeading(this, true)
    }

    fun card(c: Context, vertical: Boolean = false, build: LinearLayout.() -> Unit) = LinearLayout(c).apply {
        orientation = if (vertical) LinearLayout.VERTICAL else LinearLayout.HORIZONTAL
        gravity = if (vertical) Gravity.START else Gravity.CENTER_VERTICAL
        minimumHeight = dp(c, if (PlentyTheme.bigTouch(c)) 64 else 56)
        setPadding(dp(c, 14), dp(c, 10), dp(c, 14), dp(c, 10))
        PlentyUi.card(this)
        layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { setMargins(0, dp(c, 4), 0, dp(c, 4)) }
        build()
    }

    fun clickable(v: View, onClick: (View) -> Unit) {
        v.isClickable = true
        v.isFocusable = true
        val tv = android.util.TypedValue()
        v.context.theme.resolveAttribute(android.R.attr.selectableItemBackground, tv, true)
        v.foreground = v.context.getDrawable(tv.resourceId)
        v.setOnClickListener { onClick(it) }
    }

    /** A pill-shaped button: filled with the accent (main actions) or outlined. */
    fun button(c: Context, text: String, filled: Boolean, icon: Int? = null, onClick: (View) -> Unit): TextView {
        val accent = PlentyTheme.buttonColor(c)
        val ink = if (filled) PlentyTheme.onColor(accent) else c.getProperTextColor()
        return TextView(c).apply {
            this.text = text
            gravity = Gravity.CENTER
            textSize = 15f
            setTypeface(typeface, Typeface.BOLD)
            setTextColor(ink)
            minHeight = dp(c, if (PlentyTheme.bigTouch(c)) 56 else 48)
            setPadding(dp(c, 16), dp(c, 8), dp(c, 16), dp(c, 8))
            background = if (filled) PlentyUi.rounded(c, accent, 16) else PlentyUi.rounded(c, PlentyUi.cardColor(c), 16, stroke = PlentyTheme.mix(ink, PlentyUi.cardColor(c), 0.75f))
            if (icon != null) {
                val d = c.getDrawable(icon)?.mutate()
                d?.setTint(ink)
                d?.setBounds(0, 0, dp(c, 20), dp(c, 20))
                setCompoundDrawablesRelative(d, null, null, null)
                compoundDrawablePadding = dp(c, 8)
            }
            clickable(this, onClick)
        }
    }

    /** A chip: picked ones are filled with the accent. */
    fun chip(c: Context, text: String, on: Boolean, onClick: (View) -> Unit): TextView {
        val accent = PlentyTheme.buttonColor(c)
        val card = PlentyUi.cardColor(c)
        return TextView(c).apply {
            this.text = text
            gravity = Gravity.CENTER
            textSize = 14f
            setTextColor(if (on) PlentyTheme.onColor(accent) else c.getProperTextColor())
            if (on) setTypeface(typeface, Typeface.BOLD)
            // 48dp: big enough to tap (WCAG 2.2 AA)
            minHeight = dp(c, 48)
            minWidth = dp(c, 48)
            setPadding(dp(c, 14), dp(c, 6), dp(c, 14), dp(c, 6))
            background = if (on) PlentyUi.rounded(c, accent, 14) else PlentyUi.rounded(c, card, 14, stroke = PlentyTheme.mix(c.getProperTextColor(), card, 0.8f))
            // screen readers say "selected" for the picked one
            isSelected = on
            clickable(this, onClick)
        }
    }

    /** A small coloured pill with words in it (a status). */
    fun pill(c: Context, text: String, colour: Int): TextView = TextView(c).apply {
        this.text = text
        textSize = 12f
        setTypeface(typeface, Typeface.BOLD)
        val dark = PlentyTheme.isDark(c)
        val bg = PlentyTheme.mix(colour, PlentyUi.cardColor(c), if (dark) 0.55f else 0.82f)
        setTextColor(PlentyTheme.readableAccent(colour, bg, PlentyTheme.highContrast(c)))
        setPadding(dp(c, 10), dp(c, 3), dp(c, 10), dp(c, 3))
        background = PlentyUi.rounded(c, bg, 10)
    }

    fun flow(c: Context, views: List<View>, gap: Int = 8): View = FlowLayout(c, dp(c, gap)).apply { views.forEach { addView(it) } }


    /** Green for down and savings, red for up, amber for waiting: each readable on [behind]. */
    fun ink(c: Context, colour: Int, behind: Int = PlentyUi.cardColor(c)) = PlentyTheme.readableAccent(colour, behind, true)

    const val GREEN = 0xFF1B7A3D.toInt()
    const val RED = 0xFFB3261E.toInt()
    const val AMBER = 0xFF8A5A00.toInt()
    const val GREY = 0xFF66707F.toInt()

    /** A thing's picture from the shop's page, or a tile with a price tag. */
    fun photo(a: Activity, t: Thing, sizeDp: Int, radiusDp: Int = 14): View {
        val size = dp(a, sizeDp)
        val box = FrameLayout(a)
        val tint = tint(t.name)
        box.layoutParams = LinearLayout.LayoutParams(size, size)
        box.background = PlentyUi.rounded(a, tint, radiusDp)
        box.clipToOutline = true
        val img = ImageView(a).apply {
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            setImageResource(R.drawable.pt_ic_tag)
            scaleType = ImageView.ScaleType.FIT_CENTER
            setPadding(size / 4, size / 4, size / 4, size / 4)
            imageTintList = android.content.res.ColorStateList.valueOf(PlentyTheme.mix(tint, 0xFF000000.toInt(), 0.6f))
        }
        box.addView(img, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        val f = ThingStore.get(a).pictureOf(t)
        if (f != null) Thread {
            val b = try {
                val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                BitmapFactory.decodeFile(f.path, o)
                var s = 1
                while (o.outWidth / (s * 2) >= size && o.outHeight / (s * 2) >= size) s *= 2
                BitmapFactory.decodeFile(f.path, BitmapFactory.Options().apply { inSampleSize = s })
            } catch (_: Throwable) {
                null
            }
            if (b != null) a.runOnUiThread {
                img.setPadding(0, 0, 0, 0)
                img.imageTintList = null
                // product pictures are mostly on white
                box.setBackgroundColor(0xFFFFFFFF.toInt())
                box.background = PlentyUi.rounded(a, 0xFFFFFFFF.toInt(), radiusDp)
                img.scaleType = ImageView.ScaleType.FIT_CENTER
                img.setImageBitmap(b)
            }
        }.start()
        return box
    }

    /** A thing on the Watching or Archive list: picture, name, where, how it's going, and the price. */
    fun thingCard(a: Activity, t: Thing, sub: String, status: String, colour: Int, price: String?, onClick: () -> Unit): View = card(a) {
        addView(photo(a, t, 56))
        val words = LinearLayout(a).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(a, 14), 0, dp(a, 8), 0)
        }
        words.addView(PlentyUi.text(a, t.name, 1.05f, bold = true).apply { maxLines = 2; ellipsize = android.text.TextUtils.TruncateAt.END })
        words.addView(PlentyUi.text(a, sub, 0.85f, color = PlentyTheme.readableHint(a.getProperTextColor(), PlentyUi.cardColor(a))))
        words.addView(PlentyUi.text(a, status, 0.85f, color = ink(a, colour), bold = true))
        addView(words, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        if (price != null) addView(PlentyUi.text(a, price, 1.2f, bold = true))
        contentDescription = listOfNotNull(t.name, price, sub, status).joinToString(". ")
        clickable(this) { onClick() }
    }

    /** One row in a card with a switch at the end (an alert). [value] shows beside the switch. */
    fun switchRow(a: Activity, title: String, value: String?, on: Boolean, first: Boolean, onToggle: (Boolean) -> Unit): View {
        val box = LinearLayout(a).apply { orientation = LinearLayout.VERTICAL }
        if (!first) box.addView(View(a).apply { setBackgroundColor(a.getProperTextColor()); alpha = 0.1f }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(a, 1)))
        val row = LinearLayout(a).apply {
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = dp(a, if (PlentyTheme.bigTouch(a)) 64 else 56)
        }
        row.addView(PlentyUi.text(a, title, 1f), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        if (!value.isNullOrEmpty()) row.addView(PlentyUi.text(a, value, 0.95f, color = ink(a, a.getProperPrimaryColor())).apply { setPadding(dp(a, 8), 0, dp(a, 12), 0) })
        val sw = MyMaterialSwitch(a).apply {
            isChecked = on
            isClickable = false
            isFocusable = false
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            setColors(a.getProperTextColor(), a.getProperPrimaryColor(), a.getProperBackgroundColor())
        }
        row.addView(sw)
        row.contentDescription = listOfNotNull(title, value).joinToString(", ")
        ViewCompat.setAccessibilityDelegate(row, object : androidx.core.view.AccessibilityDelegateCompat() {
            override fun onInitializeAccessibilityNodeInfo(host: View, info: androidx.core.view.accessibility.AccessibilityNodeInfoCompat) {
                super.onInitializeAccessibilityNodeInfo(host, info)
                info.className = "android.widget.Switch"
                info.isCheckable = true
                info.isChecked = on
            }
        })
        clickable(row) { onToggle(!on) }
        box.addView(row)
        return box
    }

    /** A text box with its name over it. */
    fun field(a: Activity, label: String, value: String, type: Int, hint: String? = null): Pair<View, EditText> {
        val fill = PlentyUi.cardColor(a)
        val box = LinearLayout(a).apply { orientation = LinearLayout.VERTICAL; setPadding(0, dp(a, 8), 0, dp(a, 6)) }
        box.addView(PlentyUi.text(a, label, 0.9f, bold = true).apply { setPadding(dp(a, 4), 0, 0, dp(a, 6)) })
        val e = EditText(a).apply {
            setText(value)
            inputType = type
            isSingleLine = true
            this.hint = hint
            contentDescription = label
            setTextColor(a.getProperTextColor())
            PlentyUi.readableHint(this, fill)
            imeOptions = android.view.inputmethod.EditorInfo.IME_ACTION_DONE or android.view.inputmethod.EditorInfo.IME_FLAG_NO_EXTRACT_UI
            background = PlentyUi.rounded(a, fill, 14, stroke = PlentyTheme.mix(a.getProperTextColor(), fill, 0.5f))
            setPadding(dp(a, 14), dp(a, 12), dp(a, 14), dp(a, 12))
            minHeight = dp(a, 52)
        }
        box.addView(e, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        return box to e
    }

    const val TEXT = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
    const val ADDRESS = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
    const val MONEY = InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_DECIMAL

    private val TINTS = intArrayOf(0xFFC9D4E3.toInt(), 0xFFB9D3A4.toInt(), 0xFFE9CF9B.toInt(), 0xFFE8A08A.toInt(), 0xFFD9B8C4.toInt(), 0xFFBFD8D2.toInt())
    fun tint(name: String): Int = TINTS[Math.floorMod(name.hashCode(), TINTS.size)]

    /** A row with an icon, words and a line under them (a file, a claim, a detail). */
    fun row(a: Activity, icon: Int?, title: String, sub: String?, trailing: View? = null, onClick: (() -> Unit)? = null): View = card(a) {
        if (icon != null) addView(ImageView(a).apply {
            setImageResource(icon)
            imageTintList = android.content.res.ColorStateList.valueOf(PlentyTheme.readableAccent(a.getProperPrimaryColor(), PlentyUi.cardColor(a), PlentyTheme.highContrast(a)))
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        }, LinearLayout.LayoutParams(dp(a, 24), dp(a, 24)).apply { marginEnd = dp(a, 14) })
        val words = LinearLayout(a).apply { orientation = LinearLayout.VERTICAL }
        words.addView(PlentyUi.text(a, title, 1f, bold = true).apply { maxLines = 3; ellipsize = android.text.TextUtils.TruncateAt.END })
        if (!sub.isNullOrEmpty()) words.addView(PlentyUi.text(a, sub, 0.85f).apply { alpha = 0.75f })
        addView(words, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        trailing?.let { addView(it) }
        contentDescription = listOfNotNull(title, sub).joinToString(". ")
        if (onClick != null) clickable(this) { onClick() }
    }

    /** Words in the middle of an empty page, with a button under them. */
    fun empty(a: Activity, icon: Int, title: String, text: String, button: String?, onClick: (() -> Unit)?): View = LinearLayout(a).apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER_HORIZONTAL
        setPadding(dp(a, 32), dp(a, 56), dp(a, 32), dp(a, 32))
        addView(ImageView(a).apply {
            setImageResource(icon)
            imageTintList = android.content.res.ColorStateList.valueOf(PlentyTheme.buttonColor(a))
            alpha = 0.8f
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        }, LinearLayout.LayoutParams(dp(a, 64), dp(a, 64)))
        addView(PlentyUi.text(a, title, 1.2f, bold = true).apply { gravity = Gravity.CENTER; setPadding(0, dp(a, 16), 0, dp(a, 6)) })
        addView(PlentyUi.text(a, text, 0.95f).apply { gravity = Gravity.CENTER; alpha = 0.8f })
        if (button != null && onClick != null) addView(button(a, button, true) { onClick() }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(a, 20) })
    }
}

/** Lays children out in rows, wrapping to the next line when a row is full (chips). */
class FlowLayout(context: Context, private val gap: Int) : ViewGroup(context) {
    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val maxW = MeasureSpec.getSize(widthMeasureSpec) - paddingLeft - paddingRight
        var x = 0
        var y = 0
        var rowH = 0
        for (i in 0 until childCount) {
            val ch = getChildAt(i)
            if (ch.visibility == GONE) continue
            measureChild(ch, MeasureSpec.makeMeasureSpec(maxW, MeasureSpec.AT_MOST), heightMeasureSpec)
            if (x > 0 && x + ch.measuredWidth > maxW) {
                x = 0
                y += rowH + gap
                rowH = 0
            }
            x += ch.measuredWidth + gap
            rowH = maxOf(rowH, ch.measuredHeight)
        }
        setMeasuredDimension(MeasureSpec.getSize(widthMeasureSpec), y + rowH + paddingTop + paddingBottom)
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        val maxW = r - l - paddingLeft - paddingRight
        var x = 0
        var y = 0
        var rowH = 0
        val rtl = layoutDirection == LAYOUT_DIRECTION_RTL
        for (i in 0 until childCount) {
            val ch = getChildAt(i)
            if (ch.visibility == GONE) continue
            if (x > 0 && x + ch.measuredWidth > maxW) {
                x = 0
                y += rowH + gap
                rowH = 0
            }
            val left = if (rtl) r - l - paddingRight - x - ch.measuredWidth else paddingLeft + x
            ch.layout(left, paddingTop + y, left + ch.measuredWidth, paddingTop + y + ch.measuredHeight)
            x += ch.measuredWidth + gap
            rowH = maxOf(rowH, ch.measuredHeight)
        }
    }
}
