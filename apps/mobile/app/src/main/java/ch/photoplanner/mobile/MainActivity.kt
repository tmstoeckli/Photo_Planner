package ch.photoplanner.mobile

import android.app.Activity
import android.graphics.Color
import android.os.Bundle
import android.util.Log
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import org.json.JSONObject
import java.util.Locale

/** Etappe 1 (Gerüst): zeigt, dass die App den Rechenkern erreicht. Standort fest (Bern); Sensoren folgen in Etappe 2. */
class MainActivity : Activity() {
    private lateinit var output: TextView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val density = resources.displayMetrics.density
        val pad = (16 * density).toInt()
        val column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(pad, pad * 3, pad, pad)
            setBackgroundColor(Color.rgb(16, 18, 24))
            // Seit Android 15 reicht die Oberfläche unter die Systemleisten.
            fitsSystemWindows = true
        }
        val title = TextView(this).apply {
            text = "PhotoPlanner Pro · Mobile AR (Gerüst)"
            textSize = 20f
            setTextColor(Color.WHITE)
        }
        output = TextView(this).apply {
            textSize = 16f
            setTextColor(Color.rgb(220, 224, 232))
            setPadding(0, pad, 0, pad)
        }
        val button = Button(this).apply {
            text = "Jetzt neu rechnen"
            setOnClickListener { compute() }
        }
        column.addView(title)
        column.addView(output)
        column.addView(button, LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT))
        setContentView(column)
        compute()
    }

    private fun compute() {
        val request = JSONObject()
            .put("unixSeconds", System.currentTimeMillis() / 1000.0)
            .put("latitudeDeg", 46.9480)   // Bern, fester Standort bis Etappe 2
            .put("longitudeDeg", 7.4474)
            .put("heightM", 540.0)
        try {
            val answer = JSONObject(CoreBridge.skyNow(request.toString()))
            val sun = answer.getJSONObject("sun")
            val moon = answer.getJSONObject("moon")
            val text = String.format(
                Locale.GERMAN,
                "Bern, jetzt (UTC-Zeit des Telefons)\n\nSonne  Azimut %.2f°  Höhe %.2f°\nMond   Azimut %.2f°  Höhe %.2f°\n\nSchnittstelle v%d, %d Hinweis(e) des Kerns",
                sun.getDouble("azimuthDeg"), sun.getDouble("elevationDeg"),
                moon.getDouble("azimuthDeg"), moon.getDouble("elevationDeg"),
                answer.getInt("interfaceVersion"), answer.getJSONArray("warnings").length(),
            )
            output.text = text
            Log.i("PhotoPlanner", "skyNow ok: $answer")
        } catch (e: RuntimeException) {
            output.text = "Fehler: ${e.message}"
            Log.e("PhotoPlanner", "skyNow fehlgeschlagen", e)
        }
    }
}
