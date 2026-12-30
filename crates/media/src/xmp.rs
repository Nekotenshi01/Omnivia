//! Paquet XMP : lecture, et remplacement des seules propriétés modifiées. Tout
//! le reste du paquet est recopié à l’octet près.

use std::ops::Range;

use roxmltree::{Document, Node};

use crate::{clean, Error, Fields, Result, Tag};

const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const DC: &str = "http://purl.org/dc/elements/1.1/";
const EXIF: &str = "http://ns.adobe.com/exif/1.0/";
const PHOTOSHOP: &str = "http://ns.adobe.com/photoshop/1.0/";
const XAP: &str = "http://ns.adobe.com/xap/1.0/";

fn descriptions<'a, 'i>(document: &'a Document<'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    document
        .descendants()
        .filter(|n| n.has_tag_name((RDF, "Description")))
}

/// Texte d’une propriété : direct, ou éléments d’une liste.
fn value(node: Node<'_, '_>) -> Option<String> {
    let items: Vec<&str> = node
        .descendants()
        .filter(|n| n.has_tag_name((RDF, "li")))
        .filter_map(|n| n.text())
        .collect();
    let text = if items.is_empty() {
        node.text().unwrap_or("").to_owned()
    } else {
        items.join(", ")
    };
    clean(&text)
}

/// Propriétés du paquet : (espace de noms, nom court, préfixe et nom, valeur).
fn properties(text: &str) -> Vec<(String, String, String, String)> {
    let Ok(document) = Document::parse(text) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut add = |node: Node<'_, '_>, namespace: &str, name: &str, value: String| {
        let label = node
            .lookup_prefix(namespace)
            .map_or_else(|| name.to_owned(), |prefix| format!("{prefix}:{name}"));
        found.push((namespace.to_owned(), name.to_owned(), label, value));
    };
    for description in descriptions(&document) {
        for attribute in description.attributes() {
            let namespace = attribute.namespace().unwrap_or("");
            if namespace != RDF {
                if let Some(value) = clean(attribute.value()) {
                    add(description, namespace, attribute.name(), value);
                }
            }
        }
        for child in description.children().filter(Node::is_element) {
            let name = child.tag_name();
            if let Some(value) = value(child) {
                add(child, name.namespace().unwrap_or(""), name.name(), value);
            }
        }
    }
    found
}

pub fn read(packet: &[u8], fields: &mut Fields, tags: &mut Vec<Tag>) {
    let text = String::from_utf8_lossy(packet);
    let found = properties(trim(&text));
    let get = |namespace: &str, name: &str| {
        found
            .iter()
            .find(|p| p.0 == namespace && p.1 == name)
            .map(|p| p.3.clone())
    };
    let xmp = Fields {
        title: get(DC, "title"),
        author: get(DC, "creator"),
        description: get(DC, "description"),
        comment: get(EXIF, "UserComment"),
        date: get(EXIF, "DateTimeOriginal")
            .or_else(|| get(PHOTOSHOP, "DateCreated"))
            .or_else(|| get(XAP, "CreateDate"))
            .and_then(|d| omnivia_core::date::normalize(&d)),
    };
    fields.or(&xmp);
    tags.extend(found.into_iter().map(|(_, _, name, value)| Tag {
        group: "xmp",
        name,
        value,
    }));
}

fn trim(text: &str) -> &str {
    text.trim_matches(['\0', ' ', '\r', '\n', '\t', '\u{feff}'])
}

fn escape(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn list(element: &str, kind: &str, language: bool, value: &str) -> String {
    let attribute = if language {
        " xml:lang=\"x-default\""
    } else {
        ""
    };
    format!(
        "<{element}><rdf:{kind}><rdf:li{attribute}>{}</rdf:li></rdf:{kind}></{element}>",
        escape(value)
    )
}

/// Nouvelles propriétés ; une valeur vide ne fait que retirer l’ancienne.
fn block(changes: &Fields) -> String {
    let mut body = String::new();
    let set = |value: &Option<String>| value.clone().filter(|v| !v.is_empty());
    if let Some(v) = set(&changes.title) {
        body += &list("dc:title", "Alt", true, &v);
    }
    if let Some(v) = set(&changes.author) {
        body += &list("dc:creator", "Seq", false, &v);
    }
    if let Some(v) = set(&changes.description) {
        body += &list("dc:description", "Alt", true, &v);
    }
    if let Some(v) = set(&changes.comment) {
        body += &list("exif:UserComment", "Alt", true, &v);
    }
    if let Some(v) = set(&changes.date) {
        let date = escape(&v.replace(' ', "T"));
        body += &format!(
            "<photoshop:DateCreated>{date}</photoshop:DateCreated>\
             <exif:DateTimeOriginal>{date}</exif:DateTimeOriginal>"
        );
    }
    if body.is_empty() {
        return body;
    }
    format!(
        "<rdf:Description rdf:about=\"\" xmlns:rdf=\"{RDF}\" xmlns:dc=\"{DC}\" \
         xmlns:exif=\"{EXIF}\" xmlns:photoshop=\"{PHOTOSHOP}\">{body}</rdf:Description>"
    )
}

fn replaced(changes: &Fields, namespace: Option<&str>, name: &str) -> bool {
    match (namespace, name) {
        (Some(DC), "title") => changes.title.is_some(),
        (Some(DC), "creator") => changes.author.is_some(),
        (Some(DC), "description") => changes.description.is_some(),
        (Some(EXIF), "UserComment") => changes.comment.is_some(),
        (Some(EXIF), "DateTimeOriginal") | (Some(PHOTOSHOP), "DateCreated") => {
            changes.date.is_some()
        }
        _ => false,
    }
}

const EMPTY: &str = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"></rdf:RDF></x:xmpmeta>";

/// Paquet mis à jour. Un paquet existant illisible n’est pas écrasé.
pub fn update(existing: Option<&[u8]>, changes: &Fields) -> Result<String> {
    let owned = match existing {
        Some(bytes) => std::str::from_utf8(bytes)
            .map_err(|_| Error::Unsupported)?
            .to_owned(),
        None => EMPTY.to_owned(),
    };
    let text = trim(&owned);
    let document = Document::parse(text).map_err(|_| Error::Unsupported)?;
    let rdf = document
        .descendants()
        .find(|n| n.has_tag_name((RDF, "RDF")))
        .ok_or(Error::Unsupported)?;
    let mut removed: Vec<Range<usize>> = Vec::new();
    for description in descriptions(&document) {
        for a in description.attributes() {
            if replaced(changes, a.namespace(), a.name()) {
                removed.push(a.range());
            }
        }
        for child in description.children().filter(Node::is_element) {
            let name = child.tag_name();
            if replaced(changes, name.namespace(), name.name()) {
                removed.push(child.range());
            }
        }
    }
    // Avant la balise fermante de rdf:RDF.
    let range = rdf.range();
    let end = text[range.clone()]
        .rfind("</")
        .map(|at| range.start + at)
        .ok_or(Error::Unsupported)?;
    removed.sort_by_key(|r| r.start);
    let mut out = String::new();
    let mut at = 0;
    for r in removed {
        out.push_str(&text[at..r.start]);
        at = r.end;
    }
    out.push_str(&text[at..end]);
    out.push_str(&block(changes));
    out.push_str(&text[end..]);
    Ok(out)
}
