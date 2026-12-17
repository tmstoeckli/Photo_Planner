//! Erzeugt den mitgelieferten OpenNGC-Auszug (ADR-0021) aus den Originaldateien.
//!
//! ```text
//! cargo run -p pp-sky --example openngc_extract -- data/openngc/NGC.csv data/openngc/addendum.csv \
//!     crates/sky/data/openngc/openngc-extract.csv
//! ```
//!
//! Übernommen werden die Spalten aus `pp_sky::deepsky::EXTRACT_COLUMNS` unverändert (Semikolon, Originaltext),
//! alle Zeilen ausser `NonEx`. Vorangestellt ist ein Kommentarkopf mit Quelle und Lizenz (CC BY-SA 4.0).

use pp_sky::deepsky::{parse, EXTRACT_COLUMNS, OPENNGC_VERSION};
use std::collections::HashMap;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [inputs @ .., output] = args.as_slice() else {
        return Err("Aufruf: openngc_extract <NGC.csv> [addendum.csv …] <Ausgabe>".into());
    };
    if inputs.is_empty() {
        return Err("mindestens eine Eingabedatei".into());
    }
    let mut out = String::new();
    out.push_str(&format!(
        "# Auszug aus {OPENNGC_VERSION}\n\
         # Quelle: https://github.com/mattiaverga/OpenNGC (database_files/NGC.csv, database_files/addendum.csv)\n\
         # Credits: Mattia Verga. Lizenz: CC BY-SA 4.0, https://creativecommons.org/licenses/by-sa/4.0/\n\
         # Aenderungen fuer PhotoPlanner Pro: nur die Spalten unten, Zeilen vom Typ NonEx entfernt; Werte unveraendert.\n\
         # Dieser Auszug steht unter derselben Lizenz (CC BY-SA 4.0).\n"
    ));
    out.push_str(&EXTRACT_COLUMNS.join(";"));
    out.push('\n');
    let (mut rows, mut skipped) = (0usize, 0usize);
    let mut texts = Vec::new();
    for path in inputs {
        let text = std::fs::read_to_string(path)?;
        let mut lines = text.lines();
        let header: Vec<&str> = lines.next().ok_or("Kopfzeile fehlt")?.split(';').collect();
        let cols: HashMap<&str, usize> = header.iter().enumerate().map(|(i, n)| (n.trim(), i)).collect();
        let idx: Vec<usize> = EXTRACT_COLUMNS
            .iter()
            .map(|c| cols.get(c).copied().ok_or(format!("{path}: Spalte {c} fehlt")))
            .collect::<Result<_, _>>()?;
        for line in lines.filter(|l| !l.trim().is_empty()) {
            let f: Vec<&str> = line.split(';').collect();
            if f.get(cols["Type"]).map(|s| s.trim()) == Some("NonEx") {
                skipped += 1;
                continue;
            }
            let picked: Vec<&str> = idx.iter().map(|&i| f.get(i).copied().unwrap_or("")).collect();
            out.push_str(&picked.join(";"));
            out.push('\n');
            rows += 1;
        }
        texts.push(text);
    }
    // Gegenprobe: Auszug und Original ergeben denselben Katalog.
    let original = parse(&texts.iter().map(String::as_str).collect::<Vec<_>>())?;
    let extract = parse(&[&out])?;
    if original.objects != extract.objects {
        return Err("Auszug weicht vom Original ab".into());
    }
    std::fs::write(output, &out)?;
    println!(
        "{rows} Zeilen ({} Objekte, {} Duplikate als Zweitnamen), {skipped} NonEx ausgelassen, {} Byte → {output}",
        extract.len(),
        extract.duplicates,
        out.len()
    );
    Ok(())
}
