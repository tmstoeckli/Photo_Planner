package ch.photoplanner.mobile

/**
 * Brücke zum Rust-Rechenkern (ADR-0043). Die App rechnet nichts Astronomisches selbst: Anfrage als JSON hinein,
 * Antwort als JSON heraus. Fehler kommen als RuntimeException mit Code (`E_MOBILE_REQUEST`, `E_MOBILE_CORE`, `E_MOBILE_JNI`).
 * Gegenstück: Crate `pp-mobile-jni`, Funktion `Java_ch_photoplanner_mobile_CoreBridge_skyNow`.
 */
object CoreBridge {
    init {
        System.loadLibrary("pp_mobile_jni")
    }

    /** Stand von Sonne und Mond. Anfrage: `{"unixSeconds":…,"latitudeDeg":…,"longitudeDeg":…,"heightM":…}`. */
    @JvmStatic
    external fun skyNow(request: String): String
}
