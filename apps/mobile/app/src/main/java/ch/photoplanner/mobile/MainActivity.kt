package ch.photoplanner.mobile

import android.Manifest
import android.app.Activity
import android.content.pm.PackageManager
import android.graphics.Color
import android.graphics.Typeface
import android.hardware.GeomagneticField
import android.hardware.SensorManager
import android.os.Bundle
import android.os.SystemClock
import android.util.Log
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import org.json.JSONArray
import org.json.JSONObject
import java.util.Locale

/**
 * Etappe 2: Standort und Lage des Telefons als Startschätzung der Blickrichtung, dazu die Lage von Sonne und Mond
 * relativ zur Kamera. Alle Winkel rechnet der Rust-Kern.
 */
class MainActivity : Activity() {
    private lateinit var output: TextView
    private lateinit var sensors: Sensors
    private var sky: JSONObject? = null
    private var skyAt = 0L
    private var skyFor = ""
    private var drawnAt = 0L
    private var loggedAt = 0L

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val pad = (16 * resources.displayMetrics.density).toInt()
        val column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(pad, pad * 3, pad, pad)
        }
        val title = TextView(this).apply {
            text = "PhotoPlanner Pro · Mobile AR (Sensoren)"
            textSize = 20f
            setTextColor(Color.WHITE)
        }
        output = TextView(this).apply {
            textSize = 15f
            typeface = Typeface.MONOSPACE
            setTextColor(Color.rgb(220, 224, 232))
            setPadding(0, pad, 0, pad)
        }
        column.addView(title)
        column.addView(output)
        setContentView(ScrollView(this).apply {
            setBackgroundColor(Color.rgb(16, 18, 24))
            // Seit Android 15 reicht die Oberfläche unter die Systemleisten.
            fitsSystemWindows = true
            addView(column)
        })
        sensors = Sensors(this) { refresh() }
        if (!hasLocationPermission()) {
            requestPermissions(
                arrayOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION), 1,
            )
        }
    }

    private fun hasLocationPermission() =
        checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED ||
            checkSelfPermission(Manifest.permission.ACCESS_COARSE_LOCATION) == PackageManager.PERMISSION_GRANTED

    // Nach der Berechtigungsfrage läuft onResume erneut; dort starten die Messungen.
    override fun onResume() {
        super.onResume()
        sensors.start(hasLocationPermission())
        drawnAt = 0
        refresh()
    }

    override fun onPause() {
        sensors.stop()
        super.onPause()
    }

    private fun refresh() {
        val now = SystemClock.elapsedRealtime()
        if (now - drawnAt < 150) return
        drawnAt = now
        try {
            output.text = describe(now)
        } catch (e: RuntimeException) {
            output.text = "Fehler: ${e.message}"
            Log.e("PhotoPlanner", "Berechnung fehlgeschlagen", e)
        }
    }

    private fun fmt(format: String, vararg args: Any) = String.format(Locale.GERMAN, format, *args)

    private fun describe(now: Long): String {
        val fix = sensors.location
        val latitude = fix?.latitude ?: 46.9480 // Bern, solange kein Standort vorliegt
        val longitude = fix?.longitude ?: 7.4474
        val height = if (fix != null && fix.hasAltitude()) fix.altitude else 540.0
        val text = StringBuilder()

        text.appendLine("STANDORT")
        if (fix != null) {
            text.appendLine(fmt("%.4f° N, %.4f° O", latitude, longitude))
            text.appendLine(fmt("Genauigkeit ±%.0f m (%s)", fix.accuracy.toDouble(), fix.provider ?: "?"))
        } else {
            text.appendLine("Bern (fester Ersatzstandort)")
            text.appendLine(if (hasLocationPermission()) "Warte auf Standort …" else "Ohne Standortberechtigung")
        }

        // Sonne und Mond einmal je Sekunde; die Blickrichtung folgt jedem Messwert.
        val place = "$latitude/$longitude"
        if (sky == null || now - skyAt > 1000 || place != skyFor) {
            sky = JSONObject(
                CoreBridge.skyNow(
                    JSONObject()
                        .put("unixSeconds", System.currentTimeMillis() / 1000.0)
                        .put("latitudeDeg", latitude)
                        .put("longitudeDeg", longitude)
                        .put("heightM", height)
                        .toString(),
                ),
            )
            skyAt = now
            skyFor = place
        }
        val bodies = listOf("Sonne" to sky!!.getJSONObject("sun"), "Mond" to sky!!.getJSONObject("moon"))
        text.appendLine()
        for ((name, b) in bodies) {
            text.appendLine(fmt("%-5s Az %6.1f°  Höhe %5.1f°", name, b.getDouble("azimuthDeg"), b.getDouble("elevationDeg")))
        }

        text.appendLine()
        text.appendLine("KAMERA (Rückseite, Startschätzung)")
        val rotation = sensors.rotation
        if (!sensors.hasRotationSensor) {
            text.appendLine("Dieses Gerät hat keinen Lagesensor.")
            text.appendLine("Keine Blickrichtung möglich.")
            return text.toString()
        }
        if (rotation == null) {
            text.appendLine("Warte auf Lagesensor …")
            return text.toString()
        }
        val declination = GeomagneticField(
            latitude.toFloat(), longitude.toFloat(), height.toFloat(), System.currentTimeMillis(),
        ).declination.toDouble()
        val targets = JSONArray()
        for ((name, b) in bodies) {
            targets.put(
                JSONObject()
                    .put("name", name)
                    .put("azimuthDeg", b.getDouble("azimuthDeg"))
                    .put("elevationDeg", b.getDouble("elevationDeg")),
            )
        }
        val pose = JSONObject(
            CoreBridge.cameraPose(
                JSONObject()
                    .put("rotation", JSONArray().apply { rotation.forEach { put(it.toDouble()) } })
                    .put("declinationDeg", declination)
                    .put("targets", targets)
                    .toString(),
            ),
        )
        text.appendLine(fmt("Azimut  %6.1f°", pose.getDouble("azimuthDeg")))
        text.appendLine(fmt("Höhe    %6.1f°", pose.getDouble("elevationDeg")))
        // Ein Rundungsrest soll nicht als «-0,0» erscheinen.
        val roll = pose.getDouble("rollDeg").let { if (Math.abs(it) < 0.05) 0.0 else it }
        text.appendLine(fmt("Kippung %6.1f°", roll))
        if (pose.getBoolean("nearVertical")) text.appendLine("Fast senkrecht: Azimut unzuverlässig.")
        text.appendLine(fmt("Missweisung %.1f°", declination))
        text.appendLine(accuracyText())

        val offsets = pose.getJSONArray("targets")
        for (i in 0 until offsets.length()) {
            val o = offsets.getJSONObject(i)
            val az = o.getDouble("azimuthDifferenceDeg")
            val el = o.getDouble("elevationDifferenceDeg")
            text.appendLine()
            text.appendLine(fmt("%s: %.0f° neben der Blickrichtung", o.getString("name"), o.getDouble("separationDeg")))
            text.appendLine(
                fmt("  %.0f° %s, %.0f° %s", Math.abs(az), if (az >= 0) "rechts" else "links",
                    Math.abs(el), if (el >= 0) "höher" else "tiefer"),
            )
        }
        if (now - loggedAt > 2000) {
            loggedAt = now
            Log.i("PhotoPlanner", "pose ${if (fix != null) fix.provider else "Ersatzstandort"} $latitude $longitude $pose")
        }
        return text.toString()
    }

    private fun accuracyText(): String {
        val heading = sensors.headingAccuracyDeg?.let { fmt("Richtung laut Sensor ±%.0f°", it) }
            ?: "Richtungsgenauigkeit: keine Angabe"
        val compass = when (sensors.magnetometerStatus) {
            SensorManager.SENSOR_STATUS_ACCURACY_HIGH -> "gut"
            SensorManager.SENSOR_STATUS_ACCURACY_MEDIUM -> "mittel"
            SensorManager.SENSOR_STATUS_ACCURACY_LOW -> "schlecht (Telefon in Achten bewegen)"
            SensorManager.SENSOR_STATUS_UNRELIABLE -> "unbrauchbar (Telefon in Achten bewegen)"
            else -> "unbekannt"
        }
        return "$heading\nKompass-Kalibrierung: $compass"
    }
}
