package ch.photoplanner.mobile

import android.content.Context
import android.location.Location
import android.os.Handler
import android.os.Looper
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.net.URL
import javax.net.ssl.HttpsURLConnection

/**
 * Höhenkacheln auf dem Gerät und der daraus gerechnete Geländehorizont (Etappe 4). Geladen wird **nur auf Wunsch**
 * und nur von den Adressen, die der Rust-Kern nennt (Copernicus DEM, AWS Open Data). Alles Rechnen macht der Kern.
 */
class TerrainStore(context: Context, private val changed: () -> Unit) {
    private val dir = File(context.filesDir, "dem").apply { mkdirs() }
    private val settings = context.getSharedPreferences("terrain", Context.MODE_PRIVATE)
    private val main = Handler(Looper.getMainLooper())

    /** Sichtweite [m]; 0 = noch keine gewählt. */
    var radiusM = settings.getInt("radiusM", 0)
        private set

    /** Geländehorizont als `[[Azimut, Höhe], …]`, `null` ohne Daten. */
    var skyline: JSONArray? = null
        private set

    /** Geländehöhe am Standort [m ü. M.], `null` ohne Daten. */
    var groundHeightM: Double? = null
        private set

    /** Lesbarer Zustand für die Anzeige. */
    var status = "Gelände: nicht geladen"
        private set

    private var computedAt: Location? = null
    private var busy = false

    @Volatile
    private var cancelled = false

    fun cancel() {
        cancelled = true
    }

    private fun ask(request: JSONObject) = JSONObject(CoreBridge.terrain(request.toString()))

    private fun request(op: String, at: Location, radius: Int) =
        JSONObject().put("op", op).put("latitudeDeg", at.latitude).put("longitudeDeg", at.longitude)
            .put("radiusM", radius.toDouble())

    private fun file(name: String) = File(dir, "$name.tif")

    /** Kacheln, die der Umkreis braucht, als (Name, Adresse). */
    private fun tiles(at: Location, radius: Int): List<Pair<String, String>> {
        val tiles = ask(request("tiles", at, radius)).getJSONArray("tiles")
        return (0 until tiles.length()).map {
            tiles.getJSONObject(it).getString("name") to tiles.getJSONObject(it).getString("url")
        }
    }

    /** Kacheln auf dem Gerät. */
    fun stored(): List<File> = dir.listFiles { f -> f.isFile && f.name.endsWith(".tif") }?.toList() ?: emptyList()

    /**
     * Kacheln, die für `at` mit der gewählten Sichtweite nicht gebraucht werden (alle, wenn noch keine Sichtweite gewählt
     * ist). Sie lassen sich ohne Folgen löschen; wer sie wieder braucht, lädt sie neu.
     */
    fun unused(at: Location?): List<File> {
        val needed = if (at == null || radiusM == 0) emptySet() else tiles(at, radiusM).map { file(it.first).name }.toSet()
        return stored().filter { it.name !in needed }
    }

    /** `true`, solange geladen oder gerechnet wird (dann wird nichts gelöscht). */
    fun isBusy() = busy

    /** Löscht Kacheln; wer sie noch braucht, bekommt beim nächsten Rechnen ohne sie einen lückenhaften Horizont. */
    fun delete(files: List<File>): Int {
        if (busy) return 0
        val removed = files.count { it.delete() }
        if (removed > 0 && stored().isEmpty()) forget()
        return removed
    }

    /** Alles Geladene vergessen: Kacheln, Sichtweite und Horizont. */
    fun deleteAll(): Int {
        if (busy) return 0
        val removed = stored().count { it.delete() }
        forget()
        return removed
    }

    private fun forget() {
        radiusM = 0
        settings.edit().putInt("radiusM", 0).apply()
        skyline = null
        groundHeightM = null
        computedAt = null
        status = "Gelände: nicht geladen"
        changed()
    }

    /** Anzahl der für diese Sichtweite noch fehlenden Kacheln. */
    fun missing(at: Location, radius: Int) = tiles(at, radius).count { !file(it.first).exists() }

    /** Rechnet neu, wenn noch nichts vorliegt oder der Standort sich um mehr als 200 m verschoben hat. */
    fun update(at: Location) {
        val last = computedAt
        if (last != null && last.distanceTo(at) > 2000) { // zu weit weg, um noch zu stimmen
            skyline = null
            groundHeightM = null
        }
        if (busy || radiusM == 0 || (last != null && last.distanceTo(at) <= 200)) return
        work(at, radiusM, emptyList())
    }

    /** Lädt die fehlenden Kacheln (nach Rückfrage durch den Aufrufer) und rechnet den Horizont. */
    fun load(at: Location, radius: Int) {
        if (busy) return
        radiusM = radius
        settings.edit().putInt("radiusM", radius).apply()
        work(at, radius, tiles(at, radius).filter { !file(it.first).exists() })
    }

    private fun work(at: Location, radius: Int, downloads: List<Pair<String, String>>) {
        busy = true
        cancelled = false
        computedAt = at
        report("Gelände: wird berechnet …")
        Thread {
            var absent = 0
            try {
                downloads.forEachIndexed { index, (name, url) ->
                    if (!download(url, file(name), "Lade Kachel ${index + 1}/${downloads.size}")) absent++
                }
                report("Gelände: wird berechnet …")
                val files = JSONArray()
                for ((name, _) in tiles(at, radius)) if (file(name).exists()) files.put(file(name).absolutePath)
                if (files.length() == 0) throw IOException("noch keine Kachel für diesen Standort")
                val result = ask(request("horizon", at, radius).put("files", files))
                val complete = if (result.getBoolean("complete")) "" else
                    ", lückenhaft (Daten teils nur bis ${(result.getDouble("minCoverageM") / 1000).toInt()} km)"
                val note = if (absent > 0) ", $absent Kacheln ohne Daten" else ""
                val text = "Gelände bis ${radius / 1000} km, Boden ${result.getDouble("groundHeightM").toInt()} m$complete$note"
                Log.i("PhotoPlanner", "terrain $text")
                main.post {
                    skyline = result.getJSONArray("points")
                    groundHeightM = result.getDouble("groundHeightM")
                    finish(text)
                }
            } catch (e: Exception) {
                Log.e("PhotoPlanner", "Gelände fehlgeschlagen", e)
                main.post { finish("Gelände: ${e.message}") }
            }
        }.start()
    }

    private fun finish(text: String) {
        busy = false
        status = text
        changed()
    }

    private fun report(text: String) {
        main.post {
            status = text
            changed()
        }
    }

    /**
     * Lädt eine Kachel; `false`, wenn es dafür keine Daten gibt (offenes Meer). Bricht die Verbindung ab, wird an der
     * Stelle weitergeladen, bis zu [ATTEMPTS] Versuche. Teildateien bleiben nie liegen.
     */
    private fun download(url: String, target: File, label: String): Boolean {
        val part = File(dir, target.name + ".part")
        part.delete()
        try {
            var failure: IOException? = null
            repeat(ATTEMPTS) { attempt ->
                if (cancelled) throw IOException("abgebrochen")
                try {
                    if (!fetch(url, part, label)) return false
                    if (!part.renameTo(target)) throw IOException("Kachel nicht speicherbar")
                    return true
                } catch (e: IOException) {
                    Log.w("PhotoPlanner", "Laden unterbrochen, Versuch ${attempt + 1}", e)
                    failure = e
                    Thread.sleep(1000)
                }
            }
            throw IOException("Laden nach $ATTEMPTS Versuchen abgebrochen. Bitte Verbindung prüfen.", failure)
        } finally {
            part.delete()
        }
    }

    /** Ein Versuch: hängt an die Teildatei an. `false` bei «gibt es nicht». */
    private fun fetch(url: String, part: File, label: String): Boolean {
        val start = part.length()
        val connection = URL(url).openConnection() as HttpsURLConnection
        try {
            connection.instanceFollowRedirects = false
            connection.connectTimeout = 20_000
            connection.readTimeout = 30_000
            if (start > 0) connection.setRequestProperty("Range", "bytes=$start-")
            val code = connection.responseCode
            if (code == 404) return false
            if (code != if (start > 0) 206 else 200) throw IOException("Antwort $code beim Laden")
            val rest = connection.contentLengthLong
            val expected = start + rest
            if (rest <= 0 || expected > MAX_TILE_BYTES) throw IOException("unerwartete Grösse der Kachel")
            var done = start
            var shown = start
            connection.inputStream.use { input ->
                FileOutputStream(part, true).use { output ->
                    val buffer = ByteArray(64 * 1024)
                    while (true) {
                        if (cancelled) throw IOException("abgebrochen")
                        val n = input.read(buffer)
                        if (n < 0) break
                        done += n
                        if (done > expected) throw IOException("Kachel grösser als angekündigt")
                        output.write(buffer, 0, n)
                        if (done - shown > 2_000_000) {
                            shown = done
                            report("$label: ${done / 1_000_000} von ${expected / 1_000_000} MB")
                        }
                    }
                }
            }
            if (done != expected) throw IOException("Laden unvollständig")
            return true
        } finally {
            connection.disconnect()
        }
    }

    private companion object {
        const val MAX_TILE_BYTES = 120_000_000L
        const val ATTEMPTS = 8
    }
}
