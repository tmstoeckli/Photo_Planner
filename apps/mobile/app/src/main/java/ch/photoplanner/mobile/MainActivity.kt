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
import android.view.View
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import org.json.JSONArray
import org.json.JSONObject
import java.util.Locale

/**
 * Etappe 3: Live-Bild der Rückkamera, darüber Horizont, Sonne, Mond, Planeten und Milchstrasse an der vom Kern
 * gerechneten Stelle. Die Ausrichtung ist eine Startschätzung aus Lagesensor und Standort (Etappe 2).
 */
class MainActivity : Activity() {
    private lateinit var output: TextView
    private lateinit var sensors: Sensors
    private lateinit var camera: CameraPreview
    private lateinit var skyOverlay: Overlay
    private var cameraProblem: String? = null
    private var sky: JSONObject? = null
    private var targets = JSONArray()
    private var lines = JSONArray()
    private var declination = 0.0
    private var skyAt = 0L
    private var skyFor = ""
    private var drawnAt = 0L
    private var writtenAt = 0L
    private var loggedAt = 0L

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val pad = (12 * resources.displayMetrics.density).toInt()
        camera = CameraPreview(this) { message -> cameraProblem = message }
        skyOverlay = Overlay(this)
        // Bild und Überlagerung deckungsgleich im Verhältnis 3:4 (Hochformat).
        val picture = object : FrameLayout(this) {
            override fun onMeasure(widthSpec: Int, heightSpec: Int) {
                val width = View.MeasureSpec.getSize(widthSpec)
                super.onMeasure(widthSpec, View.MeasureSpec.makeMeasureSpec(width * 4 / 3, View.MeasureSpec.EXACTLY))
            }
        }.apply {
            clipChildren = true
            addView(camera)
            addView(skyOverlay)
        }
        output = TextView(this).apply {
            textSize = 13f
            typeface = Typeface.MONOSPACE
            setTextColor(Color.rgb(220, 224, 232))
            setPadding(pad, pad, pad, pad)
        }
        setContentView(LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Color.rgb(16, 18, 24))
            // Seit Android 15 reicht die Oberfläche unter die Systemleisten.
            fitsSystemWindows = true
            addView(picture)
            addView(ScrollView(context).apply { addView(output) })
        })
        sensors = Sensors(this) { refresh() }
        val missing = mutableListOf<String>()
        if (!hasCameraPermission()) missing += Manifest.permission.CAMERA
        if (!hasLocationPermission()) {
            missing += Manifest.permission.ACCESS_FINE_LOCATION
            missing += Manifest.permission.ACCESS_COARSE_LOCATION
        }
        if (missing.isNotEmpty()) requestPermissions(missing.toTypedArray(), 1)
    }

    private fun hasCameraPermission() = checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED

    private fun hasLocationPermission() =
        checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED ||
            checkSelfPermission(Manifest.permission.ACCESS_COARSE_LOCATION) == PackageManager.PERMISSION_GRANTED

    // Nach der Berechtigungsfrage läuft onResume erneut; dort starten die Messungen.
    override fun onResume() {
        super.onResume()
        sensors.start(hasLocationPermission())
        if (hasCameraPermission()) {
            cameraProblem = null
            camera.start()
        }
        drawnAt = 0
        writtenAt = 0
        refresh()
    }

    override fun onPause() {
        sensors.stop()
        camera.stop()
        super.onPause()
    }

    private fun refresh() {
        val now = SystemClock.elapsedRealtime()
        if (now - drawnAt < 33) return
        drawnAt = now
        try {
            val pose = update(now)
            skyOverlay.pose = pose
            if (now - writtenAt >= 200) {
                writtenAt = now
                output.text = describe(pose)
            }
            if (pose != null && now - loggedAt > 2000) {
                loggedAt = now
                log(pose)
            }
        } catch (e: RuntimeException) {
            skyOverlay.pose = null
            output.text = "Fehler: ${e.message}"
            Log.e("PhotoPlanner", "Berechnung fehlgeschlagen", e)
        }
    }

    private fun fmt(format: String, vararg args: Any) = String.format(Locale.GERMAN, format, *args)

    private fun latitude() = sensors.location?.latitude ?: 46.9480 // Bern, solange kein Standort vorliegt

    private fun longitude() = sensors.location?.longitude ?: 7.4474

    private fun target(name: String, azimuth: Double, elevation: Double) =
        JSONObject().put("name", name).put("azimuthDeg", azimuth).put("elevationDeg", elevation)

    private fun line(name: String, points: JSONArray) = JSONObject().put("name", name).put("points", points)

    /** Himmel einmal je Sekunde (oder bei neuem Standort); daraus Ziele und Linien für die Abbildung. */
    private fun updateSky(now: Long) {
        val place = "${latitude()}/${longitude()}"
        if (sky != null && now - skyAt <= 1000 && place == skyFor) return
        val fix = sensors.location
        val height = if (fix != null && fix.hasAltitude()) fix.altitude else 540.0
        val next = JSONObject(
            CoreBridge.skyNow(
                JSONObject()
                    .put("unixSeconds", System.currentTimeMillis() / 1000.0)
                    .put("latitudeDeg", latitude())
                    .put("longitudeDeg", longitude())
                    .put("heightM", height)
                    .toString(),
            ),
        )
        declination = GeomagneticField(
            latitude().toFloat(), longitude().toFloat(), height.toFloat(), System.currentTimeMillis(),
        ).declination.toDouble()

        val marks = JSONArray()
        val below = mutableSetOf<String>()
        fun add(name: String, azimuth: Double, elevation: Double) {
            marks.put(target(name, azimuth, elevation))
            if (elevation < 0) below += name
        }
        for ((name, key) in listOf("Sonne" to "sun", "Mond" to "moon")) {
            val b = next.getJSONObject(key)
            add(name, b.getDouble("azimuthDeg"), b.getDouble("elevationDeg"))
        }
        val planets = next.getJSONArray("planets")
        for (i in 0 until planets.length()) {
            val p = planets.getJSONObject(i)
            add(p.getString("name"), p.getDouble("azimuthDeg"), p.getDouble("elevationDeg"))
        }
        val way = next.getJSONObject("milkyWay")
        val centre = way.getJSONArray("galacticCentre")
        add("Galaktisches Zentrum", centre.getDouble(0), centre.getDouble(1))
        for ((name, azimuth) in listOf("N" to 0.0, "O" to 90.0, "S" to 180.0, "W" to 270.0)) add(name, azimuth, 0.0)

        // Mathematischer Horizont (Höhe 0°); das Gelände folgt in Etappe 4.
        val horizon = JSONArray()
        for (i in 0..72) horizon.put(JSONArray().put(i * 5.0).put(0.0))
        lines = JSONArray()
            .put(line("Horizont", horizon))
            .put(line("Milchstrasse", way.getJSONArray("centre")))
            .put(line("Milchstrasse oben", way.getJSONArray("upper")))
            .put(line("Milchstrasse unten", way.getJSONArray("lower")))
        targets = marks
        skyOverlay.below = below
        sky = next
        skyAt = now
        skyFor = place
    }

    /** Blickrichtung und Bildkoordinaten, `null` ohne Lagemessung. */
    private fun update(now: Long): JSONObject? {
        updateSky(now)
        val rotation = sensors.rotation ?: return null
        val request = JSONObject()
            .put("rotation", JSONArray().apply { rotation.forEach { put(it.toDouble()) } })
            .put("declinationDeg", declination)
            .put("targets", targets)
            .put("lines", lines)
        camera.view?.let { request.put("view", it) }
        return JSONObject(CoreBridge.cameraPose(request.toString()))
    }

    private fun log(pose: JSONObject) {
        val summary = JSONObject()
        for (key in listOf("azimuthDeg", "elevationDeg", "rollDeg", "fieldOfViewDeg")) summary.put(key, pose.opt(key))
        val marks = pose.getJSONArray("targets")
        for (i in 0 until marks.length()) {
            val m = marks.getJSONObject(i)
            if (!m.isNull("image")) summary.put(m.getString("name"), m.getJSONArray("image"))
        }
        Log.i("PhotoPlanner", "pose ${sensors.location?.provider ?: "Ersatzstandort"} $summary")
    }

    private fun describe(pose: JSONObject?): String {
        val fix = sensors.location
        val text = StringBuilder()
        cameraProblem?.let { text.appendLine(it) }
        if (!hasCameraPermission()) text.appendLine("Ohne Kameraberechtigung: kein Kamerabild.")
        if (camera.view == null) text.appendLine("Kameradaten fehlen: keine Überlagerung.")

        if (fix != null) {
            text.appendLine(fmt("%.4f° N, %.4f° O ±%.0f m", latitude(), longitude(), fix.accuracy.toDouble()))
        } else {
            text.appendLine("Bern (fester Ersatzstandort)")
            text.appendLine(if (hasLocationPermission()) "Warte auf Standort …" else "Ohne Standortberechtigung")
        }

        if (!sensors.hasRotationSensor) {
            text.appendLine("Kein Lagesensor: keine Blickrichtung möglich.")
            return text.toString()
        }
        if (pose == null) {
            text.appendLine("Warte auf Lagesensor …")
            return text.toString()
        }
        // Ein Rundungsrest soll nicht als «-0,0» erscheinen.
        val roll = pose.getDouble("rollDeg").let { if (Math.abs(it) < 0.05) 0.0 else it }
        text.appendLine(
            fmt("Az %.1f°  Höhe %.1f°  Kippung %.1f°", pose.getDouble("azimuthDeg"), pose.getDouble("elevationDeg"), roll),
        )
        if (pose.getBoolean("nearVertical")) text.appendLine("Fast senkrecht: Azimut unzuverlässig.")
        pose.optJSONArray("fieldOfViewDeg")?.let {
            text.appendLine(fmt("Bildwinkel %.0f° × %.0f°", it.getDouble(0), it.getDouble(1)))
        }
        text.appendLine(fmt("Missweisung %.1f°", declination))
        text.appendLine(accuracyText())

        val offsets = pose.getJSONArray("targets")
        for (i in 0..1) { // Sonne und Mond
            val o = offsets.getJSONObject(i)
            val az = o.getDouble("azimuthDifferenceDeg")
            val el = o.getDouble("elevationDifferenceDeg")
            text.appendLine(
                fmt("%-5s %.0f° %s, %.0f° %s%s", o.getString("name"), Math.abs(az), if (az >= 0) "rechts" else "links",
                    Math.abs(el), if (el >= 0) "höher" else "tiefer",
                    if (o.getString("name") in skyOverlay.below) " (unter Horizont)" else ""),
            )
        }
        text.appendLine("Startschätzung: Kompass kann um Grade abweichen.")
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
