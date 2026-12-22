//! Messung: liest alle swissALTI3D-Kacheln eines Ordners und meldet die, die nicht lesbar sind.
fn main() {
    let dir = std::env::args().nth(1).expect("Ordner");
    let (mut ok, mut bad) = (0, 0);
    for entry in std::fs::read_dir(&dir).expect("Ordner lesbar").flatten() {
        let tif = std::fs::read_dir(entry.path())
            .into_iter()
            .flatten()
            .flatten()
            .find(|f| f.path().extension().is_some_and(|e| e == "tif"));
        let Some(tif) = tif else { continue };
        let file = std::fs::File::open(tif.path()).expect("Datei lesbar");
        match pp_geo::geotiff::read_geotiff_lv95(
            std::io::BufReader::new(file),
            pp_core::coords::VerticalReference::Ln02,
            pp_core::provenance::DataSourceRef {
                id: "swisstopo-geodata".into(),
                version: "1".into(),
            },
            2.0,
        ) {
            Ok(_) => ok += 1,
            Err(e) => {
                bad += 1;
                println!("{} -> {e}", tif.path().display());
            }
        }
    }
    println!("lesbar {ok}, nicht lesbar {bad}");
}
