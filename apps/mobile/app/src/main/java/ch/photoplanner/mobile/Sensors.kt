package ch.photoplanner.mobile

import android.annotation.SuppressLint
import android.content.Context
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Bundle

/** Standort und Lage des Telefons. Liefert nur Messwerte; gerechnet wird im Rust-Kern. */
class Sensors(context: Context, private val changed: () -> Unit) : SensorEventListener, LocationListener {
    private val sensorManager = context.getSystemService(Context.SENSOR_SERVICE) as SensorManager
    private val locationManager = context.getSystemService(Context.LOCATION_SERVICE) as LocationManager
    private val rotationSensor: Sensor? = sensorManager.getDefaultSensor(Sensor.TYPE_ROTATION_VECTOR)
    private val magnetometer: Sensor? = sensorManager.getDefaultSensor(Sensor.TYPE_MAGNETIC_FIELD)

    /** Ob das Gerät überhaupt einen Lagesensor hat (sonst keine Blickrichtung). */
    val hasRotationSensor = rotationSensor != null

    /** Letzter Standort, `null` ohne Berechtigung oder Fix. */
    var location: Location? = null
        private set

    /** Rotationsmatrix 3×3 (Welt = R · Gerät), `null` vor dem ersten Messwert. */
    var rotation: FloatArray? = null
        private set

    /** Vom Sensor geschätzte Richtungsgenauigkeit [°], `null` wenn er keine angibt. */
    var headingAccuracyDeg: Double? = null
        private set

    /** Kalibrierzustand des Magnetfeldsensors (`SensorManager.SENSOR_STATUS_…`), `null` unbekannt. */
    var magnetometerStatus: Int? = null
        private set

    /** Zuletzt gemessene Magnetfeldstärke [µT], `null` ohne Magnetfeldsensor. */
    var fieldUt: Double? = null
        private set

    fun start(withLocation: Boolean) {
        rotationSensor?.let { sensorManager.registerListener(this, it, SensorManager.SENSOR_DELAY_UI) }
        // Für Kalibrierzustand und Feldstärke (Störungen); die Richtung rechnet Android im Lagesensor.
        magnetometer?.let { sensorManager.registerListener(this, it, SensorManager.SENSOR_DELAY_NORMAL) }
        if (withLocation) startLocation()
    }

    @SuppressLint("MissingPermission") // Aufruf nur nach erteilter Berechtigung
    private fun startLocation() {
        for (provider in listOf(LocationManager.GPS_PROVIDER, LocationManager.NETWORK_PROVIDER)) {
            if (provider !in locationManager.allProviders) continue
            try {
                locationManager.getLastKnownLocation(provider)?.let { take(it) }
                locationManager.requestLocationUpdates(provider, 2000L, 5f, this)
            } catch (e: SecurityException) {
                // Nur ungefährer Standort erlaubt: der GPS-Anbieter ist dann gesperrt.
            }
        }
    }

    fun stop() {
        sensorManager.unregisterListener(this)
        locationManager.removeUpdates(this)
    }

    /** Behält den genaueren Standort, ausser der alte ist über eine Minute älter. */
    private fun take(next: Location) {
        val old = location
        if (old == null || next.time - old.time > 60_000 || next.accuracy <= old.accuracy) location = next
    }

    override fun onSensorChanged(event: SensorEvent) {
        if (event.sensor.type == Sensor.TYPE_MAGNETIC_FIELD) {
            val (x, y, z) = event.values
            fieldUt = Math.sqrt((x * x + y * y + z * z).toDouble())
        }
        if (event.sensor.type != Sensor.TYPE_ROTATION_VECTOR) return
        val matrix = FloatArray(9)
        // Manche Geräte liefern mehr als 4 Werte, mit denen getRotationMatrixFromVector nicht umgehen kann.
        SensorManager.getRotationMatrixFromVector(matrix, event.values.copyOf(minOf(4, event.values.size)))
        rotation = matrix
        headingAccuracyDeg = event.values.getOrNull(4)?.takeIf { it >= 0f }?.let { Math.toDegrees(it.toDouble()) }
        changed()
    }

    override fun onAccuracyChanged(sensor: Sensor, accuracy: Int) {
        if (sensor.type == Sensor.TYPE_MAGNETIC_FIELD) magnetometerStatus = accuracy
    }

    override fun onLocationChanged(location: Location) {
        take(location)
        changed()
    }

    // Bis Android 10 verlangt die Schnittstelle diese Methoden.
    override fun onProviderEnabled(provider: String) {}

    override fun onProviderDisabled(provider: String) {}

    @Deprecated("Seit Android 10 nicht mehr aufgerufen")
    override fun onStatusChanged(provider: String?, status: Int, extras: Bundle?) {}
}
