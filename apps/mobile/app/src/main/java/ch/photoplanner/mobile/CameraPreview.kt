package ch.photoplanner.mobile

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Matrix
import android.graphics.SurfaceTexture
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraManager
import android.hardware.camera2.CameraMetadata
import android.hardware.camera2.CaptureRequest
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.util.Size
import android.view.Surface
import android.view.TextureView
import org.json.JSONObject

/**
 * Live-Bild der Rückkamera mit der eingebauten Camera2-Schnittstelle (keine Bibliothek). Es wird nichts
 * aufgenommen oder gespeichert. Die Ansicht muss im Verhältnis 3:4 (Bildschirm hoch) bzw. 4:3 (quer) angelegt sein.
 */
class CameraPreview(
    context: Context,
    /** Drehung des Bildschirms (`Surface.ROTATION_…`). */
    private val rotation: () -> Int,
    private val failed: (String) -> Unit,
) : TextureView(context), TextureView.SurfaceTextureListener {
    private val manager = context.getSystemService(Context.CAMERA_SERVICE) as CameraManager
    private val handler = Handler(Looper.getMainLooper())
    private val cameraId: String? = findBackCamera()
    private var device: CameraDevice? = null
    private var opening = false
    private var active = false

    /** Sensorfläche und Brennweite für die Abbildung im Kern, `null` ohne Rückkamera oder Angaben. */
    val view: JSONObject? = cameraId?.let { describe(it) }

    init {
        surfaceTextureListener = this
    }

    private fun findBackCamera(): String? =
        try {
            manager.cameraIdList.firstOrNull {
                manager.getCameraCharacteristics(it).get(CameraCharacteristics.LENS_FACING) ==
                    CameraMetadata.LENS_FACING_BACK
            }
        } catch (e: Exception) {
            Log.e("PhotoPlanner", "Kameraliste nicht lesbar", e)
            null
        }

    /** Nutzbare Sensorfläche = physische Grösse, verkleinert auf den aktiven Bildbereich. */
    private fun describe(id: String): JSONObject? {
        val c = manager.getCameraCharacteristics(id)
        val size = c.get(CameraCharacteristics.SENSOR_INFO_PHYSICAL_SIZE) ?: return null
        val pixels = c.get(CameraCharacteristics.SENSOR_INFO_PIXEL_ARRAY_SIZE) ?: return null
        val used = c.get(CameraCharacteristics.SENSOR_INFO_ACTIVE_ARRAY_SIZE) ?: return null
        val focal = c.get(CameraCharacteristics.LENS_INFO_AVAILABLE_FOCAL_LENGTHS)?.firstOrNull() ?: return null
        val width = size.width.toDouble() * used.width() / pixels.width
        val height = size.height.toDouble() * used.height() / pixels.height
        return JSONObject()
            .put("sensorLongMm", maxOf(width, height))
            .put("sensorShortMm", minOf(width, height))
            .put("focalMm", focal.toDouble())
    }

    /** Grösste 4:3-Vorschaugrösse bis 1600 Pixel Breite (der Sensor liegt quer). */
    private fun previewSize(id: String): Size? =
        manager.getCameraCharacteristics(id)
            .get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP)
            ?.getOutputSizes(SurfaceTexture::class.java)
            ?.filter { it.width * 3 == it.height * 4 && it.width <= 1600 }
            ?.maxByOrNull { it.width }

    fun start() {
        active = true
        open()
    }

    fun stop() {
        active = false
        device?.close()
        device = null
        opening = false
    }

    @SuppressLint("MissingPermission") // start() wird nur mit erteilter Berechtigung gerufen
    private fun open() {
        val id = cameraId
        if (!active || !isAvailable || device != null || opening) return
        if (id == null) return failed("Keine Rückkamera gefunden.")
        opening = true
        try {
            manager.openCamera(id, object : CameraDevice.StateCallback() {
                override fun onOpened(camera: CameraDevice) {
                    opening = false
                    if (!active) return camera.close()
                    device = camera
                    preview(camera)
                }

                override fun onDisconnected(camera: CameraDevice) {
                    camera.close()
                    device = null
                    opening = false
                }

                override fun onError(camera: CameraDevice, error: Int) {
                    onDisconnected(camera)
                    failed("Kamerafehler $error.")
                }
            }, handler)
        } catch (e: Exception) {
            opening = false
            failed("Kamera nicht verfügbar: ${e.message}")
        }
    }

    @Suppress("DEPRECATION") // die neue Form braucht Android 9; unterstützt wird ab Android 8
    private fun preview(camera: CameraDevice) {
        try {
            val texture = surfaceTexture ?: return
            val size = previewSize(camera.id) ?: return failed("Keine 4:3-Vorschau verfügbar.")
            texture.setDefaultBufferSize(size.width, size.height)
            val surface = Surface(texture)
            val request = camera.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW).apply {
                addTarget(surface)
                // Bildstabilisierung würde den Ausschnitt verändern und die Überlagerung verschieben.
                set(CaptureRequest.CONTROL_VIDEO_STABILIZATION_MODE, CameraMetadata.CONTROL_VIDEO_STABILIZATION_MODE_OFF)
            }
            camera.createCaptureSession(listOf(surface), object : CameraCaptureSession.StateCallback() {
                override fun onConfigured(session: CameraCaptureSession) {
                    if (device !== camera) return
                    try {
                        session.setRepeatingRequest(request.build(), null, handler)
                    } catch (e: Exception) {
                        failed("Vorschau nicht möglich: ${e.message}")
                    }
                }

                override fun onConfigureFailed(session: CameraCaptureSession) = failed("Vorschau nicht möglich.")
            }, handler)
        } catch (e: Exception) {
            failed("Vorschau nicht möglich: ${e.message}")
        }
    }

    /**
     * Die Ansicht zeigt das Kamerabild aufrecht für die natürliche Lage des Geräts, auf ihre Grösse gestreckt. Ist der
     * Bildschirm gedreht, wird es zurückgedreht; bei 90° und 270° vorher mit vertauschten Seiten skaliert.
     */
    fun applyTransform() {
        if (width == 0 || height == 0) return
        val turns = rotation()
        val matrix = Matrix()
        val centreX = width / 2f
        val centreY = height / 2f
        if (turns % 2 == 1) matrix.postScale(height.toFloat() / width, width.toFloat() / height, centreX, centreY)
        matrix.postRotate(-90f * turns, centreX, centreY)
        setTransform(matrix)
    }

    override fun onSurfaceTextureAvailable(surface: SurfaceTexture, width: Int, height: Int) {
        applyTransform()
        open()
    }

    override fun onSurfaceTextureSizeChanged(surface: SurfaceTexture, width: Int, height: Int) = applyTransform()

    /** Ohne Fläche wird die Kamera geschlossen; mit der nächsten Fläche öffnet sie neu. */
    override fun onSurfaceTextureDestroyed(surface: SurfaceTexture): Boolean {
        device?.close()
        device = null
        return true
    }

    override fun onSurfaceTextureUpdated(surface: SurfaceTexture) {}
}
