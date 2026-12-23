package ch.photoplanner.mobile

import android.Manifest
import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.Typeface
import android.hardware.GeomagneticField
import android.hardware.SensorManager
import android.hardware.display.DisplayManager
import android.location.Location
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.Gravity
import android.view.MotionEvent
import android.os.SystemClock
import android.util.DisplayMetrics
import android.util.Log
import android.view.View
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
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
    private lateinit var terrain: TerrainStore
    private var hidden: Set<String> = emptySet()
    private lateinit var project: ProjectStore
    private var projectView: JSONObject? = null
    private var projectFor = ""
    private var projectProblem: String? = null
    private var sky: JSONObject? = null
    private var targets = JSONArray()
    private var lines = JSONArray()
    private var declination = 0.0
    private var skyAt = 0L
    private var skyFor = ""
    private var drawnAt = 0L
    private var writtenAt = 0L
    private var loggedAt = 0L
    private var frames = 0
    private lateinit var trustLabel: TextView
    private var expectedFieldUt = 0.0
    private lateinit var picture: FrameLayout
    private lateinit var panel: ScrollView
    private lateinit var root: LinearLayout

    // Eine halbe Drehung ändert die Fensterform nicht und wird nur hier bemerkt.
    private val displayListener = object : DisplayManager.DisplayListener {
        override fun onDisplayChanged(displayId: Int) {
            camera.applyTransform()
            picture.requestLayout()
            drawnAt = 0
            refresh()
        }

        override fun onDisplayAdded(displayId: Int) {}

        override fun onDisplayRemoved(displayId: Int) {}
    }

    // Nachkalibrierung von Hand; gilt bis zum Beenden der App oder «Zurücksetzen».
    private var correction: JSONObject? = null
    private var calibratedAt = 0L
    private var calibratedPlace: Location? = null

    /** Zeitpunkt (Uhrzeit) der gespeicherten Nachkalibrierung, 0 = keine. Der Versatz bleibt über das Beenden der App erhalten. */
    private var savedAtMs = 0L
    private var calibrationDialog: AlertDialog? = null
    private var calibrationText: TextView? = null
    private var calibrationDone = false

    /** Von Hand eingestellter Wert k1 für die Verzeichnung (`NaN` = keiner; es gelten die Angaben des Geräts). */
    private var manualK1 = Double.NaN

    // Messmodus (Genauigkeit am Gerät): Ziel, das gerade angetippt werden soll, und der Messpunkt, der noch gerechnet wird.
    private var measuringName: String? = null
    private var probePoint: DoubleArray? = null
    private val measurementsFile by lazy { File(filesDir, "measurements.json") }
    private var aligning = false
    private var fine = false
    private var anchor: DoubleArray? = null
    private var finger: DoubleArray? = null

    // Ohne Sensorereignisse (kein Lagesensor, ruhendes Gerät) trotzdem jede Sekunde neu zeichnen.
    private val ticker = Handler(Looper.getMainLooper())
    private val tick = object : Runnable {
        override fun run() {
            refresh()
            ticker.postDelayed(this, 1000)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val pad = (12 * resources.displayMetrics.density).toInt()
        camera = CameraPreview(this, { screenRotation() }) { message -> cameraProblem = message }
        skyOverlay = Overlay(this)
        trustLabel = TextView(this).apply {
            textSize = 13f
            setTextColor(Color.BLACK)
            setPadding(pad, pad / 2, pad, pad / 2)
        }
        skyOverlay.setOnTouchListener { _, event -> drag(event) }
        // Bild und Überlagerung deckungsgleich im Verhältnis der Kamera: 3:4 bei hohem, 4:3 bei breitem Bildschirm.
        picture = object : FrameLayout(this) {
            override fun onMeasure(widthSpec: Int, heightSpec: Int) {
                val wide = displayIsWide()
                val ratio = if (wide) 4f / 3f else 3f / 4f
                // Platz für die Messwerte lassen: quer höchstens 70 % der Breite, hoch 70 % der Höhe.
                val window = resources.displayMetrics
                var width = View.MeasureSpec.getSize(widthSpec)
                var height = View.MeasureSpec.getSize(heightSpec).takeIf { it > 0 } ?: window.heightPixels
                if (window.widthPixels > window.heightPixels) width = (width * 0.7f).toInt()
                else height = (height * 0.7f).toInt()
                if (width / ratio <= height) height = (width / ratio).toInt() else width = (height * ratio).toInt()
                super.onMeasure(
                    View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY),
                    View.MeasureSpec.makeMeasureSpec(height, View.MeasureSpec.EXACTLY),
                )
            }
        }.apply {
            clipChildren = true
            addView(camera)
            addView(skyOverlay)
            addView(trustLabel, FrameLayout.LayoutParams(-2, -2, Gravity.TOP or Gravity.START))
        }
        terrain = TerrainStore(this) {
            drawnAt = 0
            writtenAt = 0
            refresh()
        }
        project = ProjectStore(this)
        val buttons = buttons()
        output = TextView(this).apply {
            textSize = 13f
            typeface = Typeface.MONOSPACE
            setTextColor(Color.rgb(220, 224, 232))
            setPadding(pad, pad, pad, pad)
        }
        panel = ScrollView(this).apply {
            addView(LinearLayout(context).apply {
                orientation = LinearLayout.VERTICAL
                addView(buttons)
                addView(output)
            })
        }
        root = LinearLayout(this).apply {
            setBackgroundColor(Color.rgb(16, 18, 24))
            // Seit Android 15 reicht die Oberfläche unter die Systemleisten.
            fitsSystemWindows = true
        }
        setContentView(root)
        arrange()
        sensors = Sensors(this) { refresh() }
        val missing = mutableListOf<String>()
        if (!hasCameraPermission()) missing += Manifest.permission.CAMERA
        if (!hasLocationPermission()) {
            missing += Manifest.permission.ACCESS_FINE_LOCATION
            missing += Manifest.permission.ACCESS_COARSE_LOCATION
        }
        if (missing.isNotEmpty()) requestPermissions(missing.toTypedArray(), 1)
        restoreCorrection()
        manualK1 = getSharedPreferences("lens", MODE_PRIVATE).getFloat("k1", Float.NaN).toDouble()
    }

    /** Zwei Knopfreihen: Ausrichten (mit «Fein» und «Zurücksetzen») und Gelände. */
    private fun buttons(): LinearLayout {
        fun button(label: String, action: Button.() -> Unit) = Button(this).apply {
            text = label
            isAllCaps = false
            setOnClickListener { action() }
        }
        val fineButton = button("Fein: aus") {
            fine = !fine
            text = if (fine) "Fein: ein" else "Fein: aus"
        }
        val align = button("Ausrichten") {
            aligning = !aligning
            text = if (aligning) "Fertig" else "Ausrichten"
            skyOverlay.hint = if (aligning) "Marken oder Bergkamm mit dem Finger aufs Bild schieben" else null
        }
        val reset = button("Zurücksetzen") {
            correction = null
            calibratedPlace = null
            forgetCorrection()
            drawnAt = 0
            writtenAt = 0
            refresh()
        }
        // Höchstens drei Knöpfe je Reihe, gleich breit: sechs in einer Reihe passen auf einem hohen Telefon nicht auf den Bildschirm.
        fun row(vararg views: Button) = LinearLayout(this).apply {
            for (v in views) addView(v, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        }
        return LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            addView(row(align, fineButton, reset))
            addView(row(
                button("Kompass …") { calibrateCompass() },
                button("Verzeichnung …") { chooseDistortion() },
                button("Messen …") { measureMenu() },
            ))
            addView(row(
                button("Gelände laden …") { chooseTerrain() },
                button("Gelände verwalten …") { manageTerrain() },
                button("Projekt …") { chooseProject() },
            ))
        }
    }

    /** Verschieben im Ausrichtmodus; die Umrechnung in Winkel macht der Kern. */
    private fun drag(event: MotionEvent): Boolean {
        if (measuringName != null && !aligning) {
            // Messmodus: ein Tippen setzt den Messpunkt; die Richtung unter dem Pixel rechnet der Kern.
            if (event.actionMasked == MotionEvent.ACTION_UP) {
                probePoint = doubleArrayOf(event.x / skyOverlay.width * 2.0 - 1.0, 1.0 - event.y / skyOverlay.height * 2.0)
                drawnAt = 0
                refresh()
            }
            return true
        }
        if (!aligning) return false
        val point = doubleArrayOf(
            event.x / skyOverlay.width * 2.0 - 1.0,
            1.0 - event.y / skyOverlay.height * 2.0,
        )
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                skyOverlay.parent.requestDisallowInterceptTouchEvent(true)
                anchor = point
                finger = point
            }
            MotionEvent.ACTION_MOVE, MotionEvent.ACTION_UP -> {
                finger = point
                if (event.actionMasked == MotionEvent.ACTION_UP) drawnAt = 0
                refresh()
                if (event.actionMasked == MotionEvent.ACTION_UP) anchor = null
            }
        }
        return true
    }

    override fun onDestroy() {
        terrain.cancel()
        super.onDestroy()
    }

    private fun toast(text: String) = Toast.makeText(this, text, Toast.LENGTH_SHORT).show()

    /** Gespeicherte Höhenkacheln zeigen und löschen (Speicher des Geräts); gelöscht wird nur nach Bestätigung. */
    private fun manageTerrain() {
        val mb = { files: List<File> -> files.sumOf { it.length() } / 1_000_000 }
        val all = terrain.stored()
        if (all.isEmpty()) {
            AlertDialog.Builder(this).setMessage("Auf dem Gerät liegen keine Höhenkacheln.")
                .setPositiveButton("OK", null).show()
            return
        }
        val unused = try {
            terrain.unused(sensors.location)
        } catch (e: Exception) {
            all // ohne Standort oder Kern: alle gelten als nicht gebraucht, gelöscht wird trotzdem nur nach Bestätigung
        }
        val builder = AlertDialog.Builder(this)
            .setTitle("Gelände auf dem Gerät")
            .setMessage(
                "${tileCount(all.size)}, ${mb(all)} MB.\n" +
                    if (unused.isEmpty()) "Alle werden für den Standort und die gewählte Sichtweite gebraucht."
                    else "${tileCount(unused.size)} (${mb(unused)} MB) werden für den Standort und die gewählte Sichtweite nicht gebraucht.",
            )
            .setNegativeButton("Schliessen", null)
            .setNeutralButton("Alle löschen …") { _, _ ->
                AlertDialog.Builder(this)
                    .setTitle("Alle ${tileCount(all.size)} löschen?")
                    .setMessage("${mb(all)} MB werden frei. Das Gelände und der Horizont fehlen danach, bis Sie die Kacheln wieder laden (ca. 40 MB je Kachel).")
                    .setPositiveButton("Löschen") { _, _ ->
                        val n = terrain.deleteAll()
                        if (n == 0 && terrain.isBusy()) toast("Es wird gerade geladen.") else toast("$n gelöscht.")
                    }
                    .setNegativeButton("Abbrechen", null)
                    .show()
            }
        if (unused.isNotEmpty())
            builder.setPositiveButton("Nicht gebrauchte löschen") { _, _ ->
                val n = terrain.delete(unused)
                if (n == 0 && terrain.isBusy()) toast("Es wird gerade geladen.") else toast("$n gelöscht.")
            }
        builder.show()
    }

    /** Sichtweite wählen, dann mit Angabe von Menge und Quelle rückfragen. Ohne Zustimmung wird nichts geladen. */
    private fun chooseTerrain() {
        val at = sensors.location
        if (at == null) {
            AlertDialog.Builder(this).setMessage("Dafür braucht es zuerst einen Standort.")
                .setPositiveButton("OK", null).show()
            return
        }
        val radii = intArrayOf(20_000, 40_000, 60_000)
        val missing = radii.map { terrain.missing(at, it) }
        val labels = radii.indices.map {
            "${radii[it] / 1000} km: " +
                if (missing[it] == 0) "vorhanden" else "${tileCount(missing[it])} laden, ca. ${missing[it] * 40} MB"
        }
        AlertDialog.Builder(this)
            .setTitle("Sichtweite des Geländes")
            .setItems(labels.toTypedArray()) { _, i ->
                if (missing[i] == 0) {
                    terrain.load(at, radii[i])
                } else {
                    AlertDialog.Builder(this)
                        .setTitle("${tileCount(missing[i])} laden?")
                        .setMessage(
                            "Ca. ${missing[i] * 40} MB, am besten im WLAN (auf dem Gerät: ${terrain.stored().sumOf { f -> f.length() } / 1_000_000} MB). Quelle: Copernicus DEM GLO-30 (AWS Open " +
                                "Data). Der Anbieter sieht Ihre IP-Adresse und die Namen der Kacheln (Gebiete von " +
                                "1° × 1°), nicht Ihren genauen Standort.\n\n$ATTRIBUTION",
                        )
                        .setPositiveButton("Laden") { _, _ -> terrain.load(at, radii[i]) }
                        .setNegativeButton("Abbrechen", null)
                        .show()
                }
            }
            .show()
    }

    /** Ohne Projekt direkt zur Dateiauswahl, sonst ersetzen oder entfernen. */
    private fun chooseProject() {
        if (!project.loaded) return openProject()
        AlertDialog.Builder(this)
            .setTitle("Projekt")
            .setItems(arrayOf("Andere Datei laden …", "Projekt entfernen")) { _, i ->
                if (i == 0) {
                    openProject()
                } else {
                    project.remove()
                    projectChanged(null)
                }
            }
            .show()
    }

    private fun openProject() {
        startActivityForResult(
            Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"),
            PICK_PROJECT,
        )
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        val uri = data?.data
        if (requestCode != PICK_PROJECT || resultCode != RESULT_OK || uri == null) return
        val message = try {
            val summary = project.import(contentResolver, uri)
            projectChanged(null)
            "Geladen: $summary"
        } catch (e: Exception) {
            Log.w("PhotoPlanner", "Projektdatei abgelehnt", e)
            "Nicht geladen: ${e.message}"
        }
        AlertDialog.Builder(this).setMessage(message).setPositiveButton("OK", null).show()
    }

    private fun projectChanged(problem: String?) {
        projectView = null
        projectFor = ""
        projectProblem = problem
        sky = null // Marken neu zusammenstellen
        drawnAt = 0
        writtenAt = 0
    }

    /** Ziele des Projekts von hier aus; ohne Standort nur Titel und Umfang. Gerechnet wird im Kern. */
    private fun updateProject(): JSONObject? {
        val fix = sensors.location
        val height = terrain.groundHeightM?.plus(EYE_HEIGHT_M) ?: fix?.takeIf { it.hasAltitude() }?.altitude
        val key = "${fix?.latitude}/${fix?.longitude}/${fix?.accuracy?.toInt()}/${height?.toInt()}"
        if (key == projectFor) return projectView
        projectFor = key
        try {
            projectView = project.view(fix?.latitude, fix?.longitude, fix?.accuracy?.toDouble(), height)
            projectProblem = null
        } catch (e: RuntimeException) {
            Log.w("PhotoPlanner", "Projekt nicht anwendbar", e)
            projectView = null
            projectProblem = "Projekt: ${e.message}"
        }
        return projectView
    }

    private fun tileCount(n: Int) = if (n == 1) "1 Höhenkachel" else "$n Höhenkacheln"

    /** Breites Fenster: Bild links, Werte rechts; sonst Bild oben. */
    private fun arrange() {
        val wide = resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE
        // Die Ansichten bleiben eingehängt: Aushängen würde die Kamerafläche zerstören.
        root.orientation = if (wide) LinearLayout.HORIZONTAL else LinearLayout.VERTICAL
        root.gravity = Gravity.CENTER_HORIZONTAL
        if (root.childCount == 0) {
            root.addView(picture, LinearLayout.LayoutParams(-2, -2))
            root.addView(panel)
        }
        panel.layoutParams = if (wide) LinearLayout.LayoutParams(0, -1, 1f) else LinearLayout.LayoutParams(-1, 0, 1f)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        anchor = null
        arrange()
        camera.applyTransform()
        drawnAt = 0
        refresh()
    }

    @Suppress("DEPRECATION") // `Context.getDisplay` braucht Android 11; unterstützt wird ab Android 8
    private fun screenRotation() = windowManager.defaultDisplay.rotation

    /** Ob der ganze Bildschirm breiter als hoch ist (nicht nur das Fenster, z. B. bei geteiltem Bildschirm). */
    @Suppress("DEPRECATION")
    private fun displayIsWide(): Boolean {
        val metrics = DisplayMetrics()
        windowManager.defaultDisplay.getRealMetrics(metrics)
        return metrics.widthPixels > metrics.heightPixels
    }

    private fun hasCameraPermission() = checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED

    private fun hasLocationPermission() =
        checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED ||
            checkSelfPermission(Manifest.permission.ACCESS_COARSE_LOCATION) == PackageManager.PERMISSION_GRANTED

    // Nach der Berechtigungsfrage läuft onResume erneut; dort starten die Messungen.
    override fun onResume() {
        super.onResume()
        sensors.start(hasLocationPermission())
        (getSystemService(DISPLAY_SERVICE) as DisplayManager).registerDisplayListener(displayListener, ticker)
        if (hasCameraPermission()) {
            cameraProblem = null
            camera.start()
        }
        drawnAt = 0
        writtenAt = 0
        refresh()
        ticker.removeCallbacks(tick)
        ticker.postDelayed(tick, 1000)
    }

    override fun onPause() {
        ticker.removeCallbacks(tick)
        (getSystemService(DISPLAY_SERVICE) as DisplayManager).unregisterDisplayListener(displayListener)
        sensors.stop()
        camera.stop()
        super.onPause()
    }

    private fun refresh() {
        updateCalibration()
        val now = SystemClock.elapsedRealtime()
        if (now - drawnAt < 33) return
        drawnAt = now
        try {
            sensors.location?.let { terrain.update(it) }
            val pose = update(now)
            val millis = SystemClock.elapsedRealtime() - now
            frames++
            skyOverlay.pose = pose
            showTrust(pose)
            if (now - writtenAt >= 200) {
                writtenAt = now
                output.text = describe(pose)
            }
            if (pose != null && now - loggedAt > 2000) {
                loggedAt = now
                log(pose, millis)
                frames = 0
            }
        } catch (e: Exception) {
            skyOverlay.pose = null
            output.text = "Fehler: ${e.javaClass.simpleName}: ${e.message}"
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
        val field = GeomagneticField(
            latitude().toFloat(), longitude().toFloat(), height.toFloat(), System.currentTimeMillis(),
        )
        declination = field.declination.toDouble()
        expectedFieldUt = field.fieldStrength / 1000.0

        val marks = JSONArray()
        fun add(name: String, azimuth: Double, elevation: Double) {
            marks.put(target(name, azimuth, elevation))
        }
        for ((name, key) in listOf("Sonne" to "sun", "Mond" to "moon")) {
            val b = next.getJSONObject(key)
            add(name, b.getDouble("azimuthDeg"), b.getDouble("apparentElevationDeg"))
        }
        val planets = next.getJSONArray("planets")
        for (i in 0 until planets.length()) {
            val p = planets.getJSONObject(i)
            add(p.getString("name"), p.getDouble("azimuthDeg"), p.getDouble("apparentElevationDeg"))
        }
        val way = next.getJSONObject("milkyWay")
        val centre = way.getJSONArray("galacticCentre")
        add("Galaktisches Zentrum", centre.getDouble(0), centre.getDouble(1))
        for ((name, azimuth) in listOf("N" to 0.0, "O" to 90.0, "S" to 180.0, "W" to 270.0)) add(name, azimuth, 0.0)

        updateProject()?.optJSONArray("targets")?.let {
            for (i in 0 until it.length()) {
                val t = it.getJSONObject(i)
                add(Overlay.PROJECT_MARK + t.getString("name"), t.getDouble("azimuthDeg"), t.getDouble("elevationDeg"))
            }
        }

        // Mathematischer Horizont (Höhe 0°); das Gelände kommt als `skyline` dazu.
        val horizon = JSONArray()
        for (i in 0..72) horizon.put(JSONArray().put(i * 5.0).put(0.0))
        lines = JSONArray()
            .put(line("Horizont", horizon))
            .put(line("Milchstrasse", way.getJSONArray("centre")))
            .put(line("Milchstrasse oben", way.getJSONArray("upper")))
            .put(line("Milchstrasse unten", way.getJSONArray("lower")))
        targets = marks
        sky = next
        skyAt = now
        skyFor = place
    }

    /** Blickrichtung und Bildkoordinaten, `null` ohne Lagemessung. */
    private fun update(now: Long): JSONObject? {
        updateSky(now)
        // Ohne Lagesensor: aufrecht nach Süden, ausgerichtet wird allein durch Schieben.
        val rotation = if (sensors.hasRotationSensor) sensors.rotation ?: return null else MANUAL_ROTATION
        val request = JSONObject()
            .put("rotation", JSONArray().apply { rotation.forEach { put(it.toDouble()) } })
            .put("declinationDeg", declination)
            .put("targets", targets)
            .put("lines", lines)
        // Die Geräteachsen der Matrix in Bildschirmachsen drehen; ohne Lagesensor gilt die Matrix schon dafür.
        request.put("screenRotationDeg", if (sensors.hasRotationSensor) screenRotation() * 90 else 0)
        camera.view?.let {
            it.put("landscape", picture.width > picture.height)
            lens()?.let { l -> it.put("distortion", l) } ?: it.remove("distortion")
            request.put("view", it)
        }
        terrain.skyline?.let { request.put("skyline", it) }
        projectView?.optJSONArray("obstacles")?.let { if (it.length() > 0) request.put("obstacles", it) }
        correction?.let { request.put("correction", it) }
        val from = anchor
        val to = finger
        var dragged = false
        if (from != null && to != null && camera.view != null && (from[0] != to[0] || from[1] != to[1])) {
            val factor = if (fine) 0.2 else 1.0
            request.put(
                "drag",
                JSONObject()
                    .put("from", JSONArray().put(from[0]).put(from[1]))
                    .put("to", JSONArray().put(from[0] + (to[0] - from[0]) * factor).put(from[1] + (to[1] - from[1]) * factor)),
            )
            anchor = to
            dragged = true
        }
        request.put("quality", quality(now))
        val probe = probePoint
        if (probe != null && camera.view != null) request.put("probe", JSONArray().put(probe[0]).put(probe[1]))
        val pose = JSONObject(CoreBridge.cameraPose(request.toString()))
        if (probe != null) {
            probePoint = null
            pose.optJSONObject("probe")?.let { recordSample(it, probe) }
        }
        if (dragged) {
            correction = pose.getJSONObject("correction")
            calibratedAt = now
            calibratedPlace = sensors.location
            saveCorrection()
            writtenAt = 0
        }
        val marks = pose.getJSONArray("targets")
        hidden = (0 until marks.length()).map { marks.getJSONObject(it) }
            .filter { it.getBoolean("hidden") }.map { it.getString("name") }.toSet()
        return pose
    }

    /** Zustand der Sensoren; bewertet wird er im Kern. Fehlende Werte lässt `put(…, null)` weg. */
    private fun quality(now: Long): JSONObject {
        val fix = sensors.location
        val calibrated = correction != null
        val moved = calibratedPlace?.let { place -> fix?.distanceTo(place)?.toDouble() }
        return JSONObject()
            .put("rotationSensor", sensors.hasRotationSensor)
            .put("headingAccuracyDeg", sensors.headingAccuracyDeg as Any?)
            .put("compassStatus", sensors.magnetometerStatus as Any?)
            .put("fieldMeasuredUt", sensors.fieldUt as Any?)
            .put("fieldExpectedUt", expectedFieldUt)
            .put("locationAccuracyM", fix?.accuracy?.toDouble() as Any?)
            .put("calibrationAgeS", (if (calibrated) (now - calibratedAt) / 1000.0 else null) as Any?)
            .put("calibrationDistanceM", (if (calibrated) moved else null) as Any?)
    }

    private fun showTrust(pose: JSONObject?) {
        val trust = pose?.optJSONObject("trust")
        if (trust == null) {
            trustLabel.visibility = View.GONE
            return
        }
        val (name, color) = when (trust.getString("level")) {
            "good" -> "gut" to Color.rgb(130, 220, 130)
            "medium" -> "mittel" to Color.rgb(250, 210, 80)
            else -> "schlecht" to Color.rgb(255, 130, 110)
        }
        val first = trust.getJSONArray("reasons").optString(0)
        trustLabel.text = "Ausrichtung: $name" + if (first.isEmpty()) "" else "\n$first"
        trustLabel.setBackgroundColor(color)
        trustLabel.visibility = View.VISIBLE
    }

    private fun log(pose: JSONObject, millis: Long) {
        val summary = JSONObject()
        for (key in listOf("azimuthDeg", "elevationDeg", "rollDeg", "fieldOfViewDeg", "correction", "trust")) summary.put(key, pose.opt(key))
        val marks = pose.getJSONArray("targets")
        for (i in 0 until marks.length()) {
            val m = marks.getJSONObject(i)
            if (!m.isNull("image")) summary.put(m.getString("name"), m.getJSONArray("image"))
        }
        Log.i("PhotoPlanner", "pose ${sensors.location?.provider ?: "Ersatzstandort"} ${millis} ms, $frames Bilder, $summary")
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

        if (!sensors.hasRotationSensor) text.appendLine("Kein Lagesensor: Blickrichtung nur durch Schieben («Ausrichten»).")
        if (pose == null) {
            text.appendLine(terrain.status)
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
        text.appendLine("Verzeichnung: ${distortionStatus()}")
        if (sensors.hasRotationSensor) text.appendLine(accuracyText())
        correction?.let {
            val from = if (savedAtMs > 0) java.text.SimpleDateFormat(" ('vom' dd.MM. HH:mm)", Locale.GERMAN).format(java.util.Date(savedAtMs)) else ""
            text.appendLine(
                fmt("Nachkalibriert: %+.1f° seitlich, %+.1f° Höhe", it.getDouble("azimuthDeg"), it.getDouble("elevationDeg")) + from,
            )
            if (Math.abs(it.getDouble("azimuthDeg")) > BIG_OFFSET_DEG)
                text.appendLine("Grosser seitlicher Versatz: Kompass gestört? Mit «Kompass …» neu kalibrieren, dann «Zurücksetzen».")
        }
        pose.optJSONObject("trust")?.getJSONArray("reasons")?.let { reasons ->
            for (i in 0 until reasons.length()) text.appendLine("• ${reasons.getString(i)}")
        }

        val offsets = pose.getJSONArray("targets")
        for (i in 0..1) { // Sonne und Mond
            val o = offsets.getJSONObject(i)
            val az = o.getDouble("azimuthDifferenceDeg")
            val el = o.getDouble("elevationDifferenceDeg")
            text.appendLine(
                fmt("%-5s %.0f° %s, %.0f° %s%s", o.getString("name"), Math.abs(az), if (az >= 0) "rechts" else "links",
                    Math.abs(el), if (el >= 0) "höher" else "tiefer",
                    if (o.getBoolean("hidden")) " (verdeckt)" else ""),
            )
        }
        describeProject(text, offsets)
        text.appendLine(terrain.status)
        if (terrain.skyline != null) text.appendLine(ATTRIBUTION)
        return text.toString()
    }

    private fun describeProject(text: StringBuilder, offsets: JSONArray) {
        projectProblem?.let { text.appendLine(it) }
        val view = projectView ?: return
        text.appendLine("Projekt «${view.getString("title")}»")
        val observer = view.optJSONObject("observer")
        if (observer == null) {
            text.appendLine("Ziele erst mit Standort.")
            return
        }
        text.appendLine(
            "Standort «${observer.getString("name")}»: ${distance(observer.getDouble("distanceM"))} entfernt",
        )
        text.appendLine(observer.getString("note"))
        val targets = view.getJSONArray("targets")
        val marks = (0 until offsets.length()).map { offsets.getJSONObject(it) }
            .filter { it.getString("name").startsWith(Overlay.PROJECT_MARK) }
        for ((i, o) in marks.withIndex()) {
            val az = o.getDouble("azimuthDifferenceDeg")
            val el = o.getDouble("elevationDifferenceDeg")
            val away = targets.optJSONObject(i)?.let { ", ${distance(it.getDouble("distanceM"))}" } ?: ""
            text.appendLine(
                fmt("%s %.0f° %s, %.0f° %s%s%s", o.getString("name"), Math.abs(az), if (az >= 0) "rechts" else "links",
                    Math.abs(el), if (el >= 0) "höher" else "tiefer", away,
                    if (o.getBoolean("hidden")) " (verdeckt)" else ""),
            )
        }
    }

    private fun distance(metres: Double) =
        if (metres < 1000) fmt("%.0f m", metres) else fmt("%.1f km", metres / 1000)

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
        return "$heading\nKompass-Kalibrierung: $compass\n${fieldText()}"
    }

    /** Gemessene gegen erwartete Feldstärke; ab 25 % Abweichung (wie im Kern, `DISTURBED_FIELD`) gilt das Feld als gestört. */
    private fun fieldText(): String {
        val measured = sensors.fieldUt ?: return "Magnetfeld: keine Messung"
        if (expectedFieldUt <= 0.0) return fmt("Magnetfeld %.0f µT", measured)
        val deviation = (measured - expectedFieldUt) / expectedFieldUt
        val base = fmt("Magnetfeld %.0f µT (erwartet %.0f µT, %+.0f %%)", measured, expectedFieldUt, deviation * 100)
        return if (Math.abs(deviation) >= 0.25) "$base: gestört (Metall, Magnet, Auto, Hülle?)" else base
    }

    /**
     * Verzeichnung des Kamerabilds für den Kern: ein von Hand gesetzter Wert gilt immer; sonst die Angaben des Geräts,
     * aber nur wenn es das Bild nicht schon selbst entzerrt (dann ist es lochkameragenau).
     */
    private fun lens(): JSONObject? {
        if (!manualK1.isNaN()) return JSONObject().put("k1", manualK1)
        return if (camera.deviceCorrects) null else camera.deviceLens
    }

    private fun distortionStatus(): String = when {
        !manualK1.isNaN() -> fmt("Eigener Wert k1 = %+.3f (%+.1f %% in der Bildecke)", manualK1, manualK1 * 100)
        camera.deviceCorrects -> "Das Gerät entzerrt das Kamerabild selbst; es wird nichts nachgerechnet."
        camera.deviceLens != null -> "Das Gerät entzerrt nicht; seine Koeffizienten werden angewendet."
        else -> "Das Gerät entzerrt nicht und nennt keine Koeffizienten: Bild gilt als verzeichnungsfrei."
    }

    /** Verzeichnung einstellen: Regler k1 von −0,10 (Tonne) bis +0,10 (Kissen), Wirkung sofort im Overlay. */
    private fun chooseDistortion() {
        val pad = (16 * resources.displayMetrics.density).toInt()
        val text = TextView(this).apply { textSize = 14f }
        val bar = android.widget.SeekBar(this).apply {
            max = 200
            progress = if (manualK1.isNaN()) 100 else Math.round(manualK1 * 1000 + 100).toInt().coerceIn(0, 200)
        }
        fun show() {
            text.text = distortionStatus() + "\n\nRegler: Linien am Bildrand müssen auf dem Bild gerade bleiben. " +
                "Links = Tonne (Mitte wölbt sich), rechts = Kissen. Mitte = kein eigener Wert."
        }
        bar.setOnSeekBarChangeListener(object : android.widget.SeekBar.OnSeekBarChangeListener {
            override fun onProgressChanged(seekBar: android.widget.SeekBar, value: Int, fromUser: Boolean) {
                if (!fromUser) return
                manualK1 = if (value == 100) Double.NaN else (value - 100) / 1000.0
                getSharedPreferences("lens", MODE_PRIVATE).edit().putFloat("k1", manualK1.toFloat()).apply()
                drawnAt = 0
                refresh()
                show()
            }

            override fun onStartTrackingTouch(seekBar: android.widget.SeekBar) {}

            override fun onStopTrackingTouch(seekBar: android.widget.SeekBar) {}
        })
        show()
        AlertDialog.Builder(this)
            .setTitle("Verzeichnung")
            .setView(LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(pad, pad, pad, pad)
                addView(text)
                addView(bar)
            })
            .setNeutralButton("Gerätewerte") { _, _ ->
                manualK1 = Double.NaN
                getSharedPreferences("lens", MODE_PRIVATE).edit().putFloat("k1", Float.NaN).apply()
                drawnAt = 0
                refresh()
            }
            .setNegativeButton("Schliessen", null)
            .show()
    }

    /** Das Ziel mit diesem Namen: wahre Richtung (aus dem Kern) und, bei Projektzielen, die Entfernung. */
    private fun expectedOf(name: String): Triple<Double, Double, Double?>? {
        for (i in 0 until targets.length()) {
            val t = targets.getJSONObject(i)
            if (t.getString("name").removePrefix(Overlay.PROJECT_MARK) != name) continue
            val project = projectView?.optJSONArray("targets")
            var distance: Double? = null
            if (project != null && t.getString("name").startsWith(Overlay.PROJECT_MARK))
                for (j in 0 until project.length()) project.getJSONObject(j).let {
                    if (it.getString("name") == name) distance = it.optDouble("distanceM").takeIf { d -> !d.isNaN() }
                }
            return Triple(t.getDouble("azimuthDeg"), t.getDouble("elevationDeg"), distance)
        }
        return null
    }

    private fun samples(): JSONArray = try {
        if (measurementsFile.exists()) JSONArray(measurementsFile.readText()) else JSONArray()
    } catch (e: Exception) {
        JSONArray()
    }

    private fun recordSample(probe: JSONObject, image: DoubleArray) {
        val name = measuringName ?: return
        val (azimuth, elevation, distance) = expectedOf(name) ?: return toast("Ziel «$name» ist gerade nicht verfügbar.")
        val fix = sensors.location
        val sample = JSONObject()
            .put("label", name)
            .put("expectedAzimuthDeg", azimuth)
            .put("expectedElevationDeg", elevation)
            .put("raw", probe.getJSONArray("raw"))
            .put("corrected", probe.getJSONArray("corrected"))
            .put("image", JSONArray().put(image[0]).put(image[1]))
            .put("hasCorrection", correction != null)
        distance?.let { sample.put("distanceM", it) }
        fix?.let { sample.put("locationAccuracyM", it.accuracy.toDouble()) }
        sensors.magnetometerStatus?.let { sample.put("compassStatus", it) }
        val all = samples().put(sample)
        measurementsFile.writeText(all.toString())
        // Den Fehler dieses Punkts nennt der Kern.
        val last = JSONObject(CoreBridge.measure(JSONObject().put("samples", JSONArray().put(sample)).toString()))
            .getJSONArray("points").getJSONObject(0)
        toast(
            fmt(
                "Punkt %d: seitlich %+.2f°, Höhe %+.2f°", all.length(), last.getDouble("rawAzimuthDeg"),
                last.getDouble("rawElevationDeg"),
            ),
        )
    }

    private fun measureMenu() {
        val count = samples().length()
        val items = mutableListOf("Ziel wählen und messen", "Auswertung ($count Punkte)", "Messreihe löschen")
        if (measuringName != null) items += "Messmodus beenden"
        AlertDialog.Builder(this)
            .setTitle(measuringName?.let { "Messen: $it" } ?: "Messen")
            .setItems(items.toTypedArray()) { _, i ->
                when (i) {
                    0 -> chooseMeasureTarget()
                    1 -> showMeasurements()
                    2 -> AlertDialog.Builder(this)
                        .setTitle("Messreihe löschen?")
                        .setMessage("$count Messpunkte werden gelöscht.")
                        .setPositiveButton("Löschen") { _, _ -> measurementsFile.delete() }
                        .setNegativeButton("Abbrechen", null)
                        .show()
                    else -> stopMeasuring()
                }
            }
            .setNegativeButton("Schliessen", null)
            .show()
    }

    private fun stopMeasuring() {
        measuringName = null
        skyOverlay.hint = null
    }

    /** Ziele, deren wahre Richtung bekannt ist: Sonne, Mond, Planeten und die Ziele des Projekts. */
    private fun chooseMeasureTarget() {
        val names = (0 until targets.length()).map { targets.getJSONObject(it).getString("name") }
            .filter { it !in listOf("N", "O", "S", "W", "Galaktisches Zentrum") }
        if (names.isEmpty()) return toast("Keine Ziele verfügbar.")
        AlertDialog.Builder(this)
            .setTitle("Welches Ziel messen?")
            .setItems(names.map { it.removePrefix(Overlay.PROJECT_MARK) }.toTypedArray()) { _, i ->
                aligning = false
                measuringName = names[i].removePrefix(Overlay.PROJECT_MARK)
                skyOverlay.hint = "Messen: tippen Sie dorthin, wo «${measuringName}» im Kamerabild liegt"
            }
            .setNegativeButton("Abbrechen", null)
            .show()
    }

    private fun showMeasurements() {
        val all = samples()
        if (all.length() == 0) return toast("Noch keine Messpunkte.")
        val report = JSONObject(CoreBridge.measure(JSONObject().put("samples", all).toString()))
        val raw = report.getJSONObject("raw")
        val text = StringBuilder()
        text.appendLine("${report.getInt("count")} Messpunkte")
        text.appendLine(
            fmt(
                "Nur Sensoren: Versatz %+.2f° seitlich, %+.2f° Höhe; Streuung %.2f° / %.2f°; Fehler mittel %.2f°, grösster %.2f°",
                raw.getDouble("meanAzimuthDeg"), raw.getDouble("meanElevationDeg"), raw.getDouble("stdAzimuthDeg"),
                raw.getDouble("stdElevationDeg"), raw.getDouble("rmsDeg"), raw.getDouble("maxDeg"),
            ),
        )
        report.optJSONObject("corrected")?.let {
            text.appendLine(
                fmt(
                    "Mit Nachkalibrierung: Fehler mittel %.2f°, grösster %.2f°, Versatz %+.2f° / %+.2f°",
                    it.getDouble("rmsDeg"), it.getDouble("maxDeg"), it.getDouble("meanAzimuthDeg"), it.getDouble("meanElevationDeg"),
                ),
            )
        }
        if (!report.isNull("centreSpreadDeg")) text.appendLine(fmt("Streuung in der Bildmitte %.2f°", report.getDouble("centreSpreadDeg")))
        if (!report.isNull("edgeSpreadDeg")) text.appendLine(fmt("Streuung am Bildrand %.2f°", report.getDouble("edgeSpreadDeg")))
        if (!report.isNull("positionBoundDeg")) text.appendLine(fmt("Standort erklärt bis zu %.2f°", report.getDouble("positionBoundDeg")))
        val notes = report.getJSONArray("notes")
        for (i in 0 until notes.length()) text.appendLine("• ${notes.getString(i)}")
        val view = TextView(this).apply {
            textSize = 13f
            setPadding(48, 32, 48, 32)
            this.text = text.toString()
        }
        AlertDialog.Builder(this)
            .setTitle("Messreihe")
            .setView(ScrollView(this).apply { addView(view) })
            .setPositiveButton("Teilen") { _, _ ->
                val export = JSONObject()
                    .put("device", "${android.os.Build.MANUFACTURER} ${android.os.Build.MODEL}, Android ${android.os.Build.VERSION.RELEASE}")
                    .put("distortion", lens() as Any?)
                    .put("samples", all)
                    .put("report", report)
                startActivity(
                    Intent.createChooser(
                        Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, export.toString(2)),
                        "Messreihe teilen",
                    ),
                )
            }
            .setNegativeButton("Schliessen", null)
            .show()
    }

    private fun saveCorrection() {
        val now = System.currentTimeMillis()
        savedAtMs = now
        val place = calibratedPlace
        getSharedPreferences("calibration", MODE_PRIVATE).edit()
            .putString("correction", correction?.toString())
            .putLong("savedAtMs", now)
            .putString("place", place?.let { "${it.latitude},${it.longitude}" })
            .apply()
    }

    private fun forgetCorrection() {
        savedAtMs = 0L
        getSharedPreferences("calibration", MODE_PRIVATE).edit().clear().apply()
    }

    /** Stellt den Versatz der letzten Nachkalibrierung wieder her; der Kern wertet ihn nach seinem Alter und Ort als veraltet. */
    private fun restoreCorrection() {
        val prefs = getSharedPreferences("calibration", MODE_PRIVATE)
        val saved = prefs.getString("correction", null) ?: return
        try {
            correction = JSONObject(saved)
            savedAtMs = prefs.getLong("savedAtMs", 0L)
            val age = (System.currentTimeMillis() - savedAtMs).coerceAtLeast(0L)
            calibratedAt = SystemClock.elapsedRealtime() - age
            calibratedPlace = prefs.getString("place", null)?.split(",")?.takeIf { it.size == 2 }?.let {
                Location("saved").apply {
                    latitude = it[0].toDouble()
                    longitude = it[1].toDouble()
                }
            }
        } catch (e: Exception) {
            Log.w("PhotoPlanner", "Gespeicherter Versatz nicht lesbar", e)
            correction = null
            forgetCorrection()
        }
    }

    /** Kompass kalibrieren: Anleitung mit Anzeige, die sich laufend nachführt, bis Android «gut» meldet. */
    private fun calibrateCompass() {
        val pad = (16 * resources.displayMetrics.density).toInt()
        val view = TextView(this).apply {
            textSize = 15f
            setPadding(pad, pad, pad, pad)
        }
        calibrationText = view
        calibrationDone = false
        calibrationDialog = AlertDialog.Builder(this)
            .setTitle("Kompass kalibrieren")
            .setView(view)
            .setNegativeButton("Schliessen", null)
            .setOnDismissListener {
                calibrationDialog = null
                calibrationText = null
            }
            .show()
        updateCalibration()
    }

    private fun updateCalibration() {
        val view = calibrationText ?: return
        val status = sensors.magnetometerStatus
        val good = status == SensorManager.SENSOR_STATUS_ACCURACY_HIGH
        if (good && !calibrationDone) toast("Kompass kalibriert.")
        calibrationDone = good
        view.text = (if (good) "Fertig: Android meldet den Kompass als gut.\n\n" else
            "Bewegen Sie das Telefon langsam in einer liegenden Acht (∞) und drehen Sie es dabei um alle Achsen. " +
                "Weg von Metall, Magneten, Autos, Lautsprechern und Stahlbeton.\n\n") + accuracyText()
    }

    private companion object {
        const val PICK_PROJECT = 2
        const val EYE_HEIGHT_M = 1.6

        /** Ab diesem seitlichen Versatz [°] der Nachkalibrierung wird auf eine mögliche Störung hingewiesen. */
        const val BIG_OFFSET_DEG = 10.0

        /** Aufrecht, Blick nach Süden (Welt = R · Gerät), für Geräte ohne Lagesensor. */
        val MANUAL_ROTATION = floatArrayOf(-1f, 0f, 0f, 0f, 0f, 1f, 0f, 1f, 0f)

        const val ATTRIBUTION = "Höhendaten: © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018 " +
            "provided under COPERNICUS by the European Union and ESA."
    }
}
