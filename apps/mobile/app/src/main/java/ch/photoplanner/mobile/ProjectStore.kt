package ch.photoplanner.mobile

import android.content.ContentResolver
import android.content.Context
import android.net.Uri
import org.json.JSONObject
import java.io.File
import java.io.IOException

/**
 * Die eine geladene Projektdatei vom Desktop (ADR-0055), als Kopie im App-Speicher. Format und Rechnung liegen
 * im Rust-Kern; hier wird nur gelesen, gespeichert und gefragt.
 */
class ProjectStore(context: Context) {
    private val file = File(context.filesDir, "project.json")
    private var text: String? = if (file.exists()) file.readText() else null

    val loaded get() = text != null

    /** Übernimmt eine gewählte Datei, wenn der Kern sie annimmt; liefert Titel und Umfang. */
    fun import(resolver: ContentResolver, uri: Uri): String {
        val bytes = resolver.openInputStream(uri)?.use { input ->
            val out = java.io.ByteArrayOutputStream()
            val buffer = ByteArray(64 * 1024)
            while (true) {
                val n = input.read(buffer)
                if (n < 0) break
                out.write(buffer, 0, n)
                if (out.size() > MAX_BYTES) throw IOException("Datei zu gross")
            }
            out.toByteArray()
        } ?: throw IOException("Datei nicht lesbar")
        val next = String(bytes, Charsets.UTF_8)
        val answer = JSONObject(CoreBridge.project(JSONObject().put("file", next).toString()))
        file.writeText(next)
        text = next
        return "«${answer.getString("title")}»: ${answer.getInt("observerCount")} Standort(e), ${answer.getInt("targetCount")} Ziel(e)"
    }

    fun remove() {
        file.delete()
        text = null
    }

    /** Was am jetzigen Standort gilt, `null` ohne Projekt. */
    fun view(latitude: Double?, longitude: Double?, accuracyM: Double?, heightM: Double?): JSONObject? {
        val current = text ?: return null
        val request = JSONObject()
            .put("file", current)
            .put("latitudeDeg", latitude as Any?)
            .put("longitudeDeg", longitude as Any?)
            .put("accuracyM", accuracyM as Any?)
            .put("heightM", heightM as Any?)
        return JSONObject(CoreBridge.project(request.toString()))
    }

    private companion object {
        const val MAX_BYTES = 4_000_000
    }
}
