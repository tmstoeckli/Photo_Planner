//! Kleiner XML-Schreib- und Lesebaustein für GPX und KML.
//!
//! Der Leser baut einen Baum aus Elementen mit lokalen Namen (ohne Präfix) und kennt nur die fünf vordefinierten
//! Entitäten und Zeichenreferenzen. Dokumenttypen mit internem Teil (`<!DOCTYPE … [ … ]>`) werden abgewiesen,
//! damit keine Entitäten erweitert werden («Billion Laughs»); die Schachtelungstiefe ist begrenzt.

use crate::{ExchangeError, ExchangeResult};

/// Maskiert Text für Elementinhalt und Attribute (mit doppelten Anführungszeichen).
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            // In XML 1.0 unzulässige Steuerzeichen werden weggelassen.
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            c => out.push(c),
        }
    }
    out
}

/// Element des gelesenen Baums.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Element {
    /// Lokaler Name (ohne Namensraum-Präfix).
    pub name: String,
    /// Attribute mit lokalem Namen.
    pub attributes: Vec<(String, String)>,
    /// Kindelemente.
    pub children: Vec<Element>,
    /// Zusammengefasster Textinhalt (ohne Kindelemente).
    pub text: String,
}

impl Element {
    /// Wert eines Attributs.
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attributes.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    /// Erstes Kind mit diesem Namen.
    pub fn child(&self, name: &str) -> Option<&Element> {
        self.children.iter().find(|c| c.name == name)
    }

    /// Getrimmter Text des ersten Kinds mit diesem Namen (leer = `None`).
    pub fn child_text(&self, name: &str) -> Option<String> {
        self.child(name)
            .map(|c| c.text.trim().to_string())
            .filter(|t| !t.is_empty())
    }

    /// Alle Nachkommen (Tiefensuche, in Dokumentreihenfolge) mit diesem Namen.
    pub fn descendants<'a>(&'a self, name: &str, out: &mut Vec<&'a Element>) {
        for c in &self.children {
            if c.name == name {
                out.push(c);
            }
            c.descendants(name, out);
        }
    }
}

const MAX_DEPTH: usize = 256;

fn local(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_string()
}

fn unescape(s: &str) -> ExchangeResult<String> {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let end = after
            .find(';')
            .ok_or_else(|| ExchangeError::Format("XML: Entität ohne «;»".into()))?;
        let ent = &after[..end];
        let c = match ent {
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            "quot" => '"',
            "apos" => '\'',
            _ if ent.starts_with("#x") || ent.starts_with("#X") => u32::from_str_radix(&ent[2..], 16)
                .ok()
                .and_then(char::from_u32)
                .ok_or_else(|| ExchangeError::Format(format!("XML: Zeichenreferenz &{ent}; ungültig")))?,
            _ if ent.starts_with('#') => ent[1..]
                .parse::<u32>()
                .ok()
                .and_then(char::from_u32)
                .ok_or_else(|| ExchangeError::Format(format!("XML: Zeichenreferenz &{ent}; ungültig")))?,
            _ => return Err(ExchangeError::Format(format!("XML: unbekannte Entität &{ent};"))),
        };
        out.push(c);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn parse_tag(inner: &str) -> ExchangeResult<(String, Vec<(String, String)>)> {
    let inner = inner.trim();
    let name_end = inner.find(|c: char| c.is_whitespace()).unwrap_or(inner.len());
    let name = &inner[..name_end];
    if name.is_empty() {
        return Err(ExchangeError::Format("XML: Element ohne Namen".into()));
    }
    let mut attrs = Vec::new();
    let mut rest = inner[name_end..].trim_start();
    while !rest.is_empty() {
        let eq = rest
            .find('=')
            .ok_or_else(|| ExchangeError::Format(format!("XML: Attribut ohne Wert in <{name}>")))?;
        let key = rest[..eq].trim();
        let after = rest[eq + 1..].trim_start();
        let quote = after
            .chars()
            .next()
            .filter(|c| *c == '"' || *c == '\'')
            .ok_or_else(|| ExchangeError::Format(format!("XML: Attributwert ohne Anführungszeichen in <{name}>")))?;
        let close = after[1..]
            .find(quote)
            .ok_or_else(|| ExchangeError::Format(format!("XML: Attributwert nicht geschlossen in <{name}>")))?;
        attrs.push((local(key), unescape(&after[1..1 + close])?));
        rest = after[close + 2..].trim_start();
    }
    Ok((local(name), attrs))
}

/// Liest ein XML-Dokument und gibt das Wurzelelement zurück.
pub fn parse(input: &str) -> ExchangeResult<Element> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut stack: Vec<Element> = Vec::new();
    let mut root: Option<Element> = None;
    let mut pos = 0;
    let bytes = input.as_bytes();
    while pos < input.len() {
        if bytes[pos] != b'<' {
            let next = input[pos..].find('<').map(|i| pos + i).unwrap_or(input.len());
            let text = &input[pos..next];
            match stack.last_mut() {
                Some(top) => top.text.push_str(&unescape(text)?),
                None if text.trim().is_empty() => {}
                None => return Err(ExchangeError::Format("XML: Text ausserhalb des Wurzelelements".into())),
            }
            pos = next;
            continue;
        }
        let rest = &input[pos..];
        if rest.starts_with("<?") {
            let end = rest
                .find("?>")
                .ok_or_else(|| ExchangeError::Format("XML: Verarbeitungsanweisung nicht geschlossen".into()))?;
            pos += end + 2;
        } else if rest.starts_with("<!--") {
            let end = rest
                .find("-->")
                .ok_or_else(|| ExchangeError::Format("XML: Kommentar nicht geschlossen".into()))?;
            pos += end + 3;
        } else if rest.starts_with("<![CDATA[") {
            let end = rest
                .find("]]>")
                .ok_or_else(|| ExchangeError::Format("XML: CDATA nicht geschlossen".into()))?;
            if let Some(top) = stack.last_mut() {
                top.text.push_str(&rest[9..end]);
            }
            pos += end + 3;
        } else if rest.starts_with("<!") {
            let end = rest
                .find('>')
                .ok_or_else(|| ExchangeError::Format("XML: Deklaration nicht geschlossen".into()))?;
            if rest[..end].contains('[') {
                return Err(ExchangeError::Format(
                    "XML: Dokumenttyp mit eigenen Entitäten wird nicht gelesen".into(),
                ));
            }
            pos += end + 1;
        } else if let Some(stripped) = rest.strip_prefix("</") {
            let end = stripped
                .find('>')
                .ok_or_else(|| ExchangeError::Format("XML: Endtag nicht geschlossen".into()))?;
            let name = local(stripped[..end].trim());
            let el = stack
                .pop()
                .ok_or_else(|| ExchangeError::Format(format!("XML: Endtag </{name}> ohne Anfang")))?;
            if el.name != name {
                return Err(ExchangeError::Format(format!(
                    "XML: Endtag </{name}> passt nicht zu <{}>",
                    el.name
                )));
            }
            match stack.last_mut() {
                Some(parent) => parent.children.push(el),
                None => root = Some(el),
            }
            pos += end + 3;
        } else {
            // Starttag; «>» in Attributwerten berücksichtigen.
            let mut quote: Option<u8> = None;
            let mut end = None;
            for (i, &b) in bytes[pos + 1..].iter().enumerate() {
                match quote {
                    Some(q) if b == q => quote = None,
                    Some(_) => {}
                    None if b == b'"' || b == b'\'' => quote = Some(b),
                    None if b == b'>' => {
                        end = Some(pos + 1 + i);
                        break;
                    }
                    None => {}
                }
            }
            let end = end.ok_or_else(|| ExchangeError::Format("XML: Starttag nicht geschlossen".into()))?;
            let mut inner = &input[pos + 1..end];
            let self_closing = inner.ends_with('/');
            if self_closing {
                inner = &inner[..inner.len() - 1];
            }
            let (name, attributes) = parse_tag(inner)?;
            if root.is_some() {
                return Err(ExchangeError::Format("XML: mehr als ein Wurzelelement".into()));
            }
            let el = Element {
                name,
                attributes,
                ..Element::default()
            };
            if self_closing {
                match stack.last_mut() {
                    Some(parent) => parent.children.push(el),
                    None => root = Some(el),
                }
            } else {
                if stack.len() >= MAX_DEPTH {
                    return Err(ExchangeError::Format("XML: zu tief geschachtelt".into()));
                }
                stack.push(el);
            }
            pos = end + 1;
        }
    }
    if let Some(open) = stack.last() {
        return Err(ExchangeError::Format(format!("XML: <{}> nicht geschlossen", open.name)));
    }
    root.ok_or_else(|| ExchangeError::Format("XML: kein Wurzelelement".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_and_parse_round_trip() {
        let s = "Bärg & «Tal» <1> \"x\" 'y'";
        let doc = format!(
            "<?xml version=\"1.0\"?><a k=\"{}\"><b>{}</b><c/></a>",
            escape(s),
            escape(s)
        );
        let root = parse(&doc).expect("lesbar");
        assert_eq!(root.name, "a");
        assert_eq!(root.attr("k"), Some(s));
        assert_eq!(root.child_text("b").as_deref(), Some(s));
        assert!(root.child("c").is_some());
    }

    #[test]
    fn namespaces_comments_cdata_and_references() {
        let doc = "\u{feff}<!-- x --><kml:kml xmlns:kml=\"u\"><kml:name><![CDATA[A<B]]> &#x41;&#66;</kml:name>\
                   <p a='1>2'/></kml:kml>";
        let root = parse(doc).expect("lesbar");
        assert_eq!(root.name, "kml");
        assert_eq!(root.child_text("name").as_deref(), Some("A<B AB"));
        assert_eq!(root.child("p").and_then(|p| p.attr("a")), Some("1>2"));
    }

    #[test]
    fn rejects_entities_and_broken_documents() {
        assert!(parse("<!DOCTYPE a [<!ENTITY x \"y\">]><a>&x;</a>").is_err());
        assert!(parse("<a><b></a>").is_err());
        assert!(parse("<a>").is_err());
        assert!(parse("<a>&unknown;</a>").is_err());
        assert!(parse("<a/><b/>").is_err());
        assert!(parse("").is_err());
        let deep = "<a>".repeat(300) + &"</a>".repeat(300);
        assert!(parse(&deep).is_err());
    }
}
