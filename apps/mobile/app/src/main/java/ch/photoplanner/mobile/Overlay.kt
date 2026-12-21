package ch.photoplanner.mobile

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.view.View
import org.json.JSONObject

/**
 * Zeichnet die vom Kern gelieferten Bildkoordinaten (x nach rechts, y nach oben, ±1 = Bildrand) über das
 * Kamerabild. Gerechnet wird hier nichts Astronomisches.
 */
class Overlay(context: Context) : View(context) {
    private val dp = resources.displayMetrics.density
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val text = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textSize = 13 * dp
        setShadowLayer(3 * dp, 0f, 0f, Color.BLACK)
    }

    /** Antwort von `cameraPose`; `null` zeichnet nichts. */
    var pose: JSONObject? = null
        set(value) {
            field = value
            invalidate()
        }

    /** Name → unter dem Horizont (wird blass gezeichnet). */
    var below: Set<String> = emptySet()

    private fun px(x: Double) = ((x + 1) / 2 * width).toFloat()

    private fun py(y: Double) = ((1 - y) / 2 * height).toFloat()

    override fun onDraw(canvas: Canvas) {
        val current = pose ?: return
        val lines = current.getJSONArray("lines")
        for (i in 0 until lines.length()) {
            val line = lines.getJSONObject(i)
            val horizon = line.getString("name") == "Horizont"
            stroke.color = if (horizon) Color.argb(220, 255, 255, 255) else Color.argb(170, 140, 180, 255)
            stroke.strokeWidth = (if (horizon || line.getString("name") == "Milchstrasse") 2f else 1f) * dp
            val points = line.getJSONArray("points")
            val path = Path()
            var drawing = false
            for (j in 0 until points.length()) {
                val p = points.optJSONArray(j)
                if (p == null) {
                    drawing = false // hinter der Kamera: Linie unterbrechen
                    continue
                }
                val x = px(p.getDouble(0))
                val y = py(p.getDouble(1))
                if (drawing) path.lineTo(x, y) else path.moveTo(x, y)
                drawing = true
            }
            canvas.drawPath(path, stroke)
        }

        val targets = current.getJSONArray("targets")
        for (i in 0 until targets.length()) {
            val t = targets.getJSONObject(i)
            val image = t.optJSONArray("image") ?: continue
            val x = px(image.getDouble(0))
            val y = py(image.getDouble(1))
            if (x < -width || x > 2 * width || y < -height || y > 2 * height) continue
            val name = t.getString("name")
            val (color, radius) = style(name)
            val alpha = if (name in below) 110 else 255
            stroke.color = color
            stroke.alpha = alpha
            stroke.strokeWidth = 2 * dp
            text.color = color
            text.alpha = alpha
            if (radius > 0) canvas.drawCircle(x, y, radius * dp, stroke)
            canvas.drawText(name, x + (radius + 4) * dp, y - 4 * dp, text)
        }
    }

    private fun style(name: String): Pair<Int, Float> =
        when (name) {
            "Sonne" -> Color.rgb(255, 210, 60) to 12f
            "Mond" -> Color.rgb(235, 235, 245) to 10f
            "Galaktisches Zentrum" -> Color.rgb(140, 180, 255) to 7f
            "N", "O", "S", "W" -> Color.WHITE to 0f
            else -> Color.rgb(255, 150, 110) to 5f
        }
}
