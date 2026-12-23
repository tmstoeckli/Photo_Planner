package ch.photoplanner.mobile

/**
 * Brücke zum Rust-Rechenkern (ADR-0043). Die App rechnet nichts Astronomisches selbst: Anfrage als JSON hinein,
 * Antwort als JSON heraus. Fehler kommen als RuntimeException mit Code (`E_MOBILE_REQUEST`, `E_MOBILE_CORE`, `E_MOBILE_JNI`).
 * Gegenstück: Crate `pp-mobile-jni`, je Methode eine Funktion `Java_ch_photoplanner_mobile_CoreBridge_…`.
 */
object CoreBridge {
    init {
        System.loadLibrary("pp_mobile_jni")
    }

    /** Stand von Sonne und Mond. Anfrage: `{"unixSeconds":…,"latitudeDeg":…,"longitudeDeg":…,"heightM":…}`. */
    @JvmStatic
    external fun skyNow(request: String): String

    /** Blickrichtung der Kamera aus der Rotationsmatrix: `{"rotation":[9],"declinationDeg":…,"targets":[…]}`. */
    @JvmStatic
    external fun cameraPose(request: String): String

    /** Gelände: `{"op":"tiles"|"horizon","latitudeDeg":…,"longitudeDeg":…,"radiusM":…,"files":[…]}`. */
    @JvmStatic
    external fun terrain(request: String): String

    /** Auswertung des Messmodus: `{"samples":[…]}` (Messpunkte, siehe Kern `measure`). */
    @JvmStatic
    external fun measure(request: String): String

    /** Projektdatei vom Desktop: `{"file":…,"latitudeDeg":…,"longitudeDeg":…,"accuracyM":…,"heightM":…}`. */
    @JvmStatic
    external fun project(request: String): String
}
