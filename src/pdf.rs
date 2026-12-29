use lopdf::Document;
#[cfg(any(windows, test))]
use lopdf::{Object, ObjectId};
use std::path::Path;

#[cfg(any(windows, test))]
const INHERITED_PAGE_KEYS: &[&[u8]] = &[
    b"MediaBox",
    b"CropBox",
    b"Resources",
    b"Rotate",
    b"UserUnit",
];

pub fn page_count(path: &Path) -> Result<u32, String> {
    let document =
        Document::load(path).map_err(|error| format!("Could not open the PDF: {error}"))?;
    let count = document.get_pages().len() as u32;
    if count == 0 {
        Err("No pages found in the PDF".to_string())
    } else {
        Ok(count)
    }
}

#[cfg(windows)]
pub fn extract_pages(path: &Path, pages: &[u32], rotate_180: bool) -> Result<Vec<u8>, String> {
    let mut document =
        Document::load(path).map_err(|error| format!("Could not open the PDF: {error}"))?;
    extract_from_document(&mut document, pages, rotate_180)
}

#[cfg(any(windows, test))]
fn extract_from_document(
    document: &mut Document,
    pages: &[u32],
    rotate_180: bool,
) -> Result<Vec<u8>, String> {
    if pages.is_empty() {
        return Err("No pages selected".to_string());
    }

    let catalog = document
        .catalog()
        .map_err(|error| format!("Could not read the PDF catalog: {error}"))?;
    let pages_root_id = catalog
        .get(b"Pages")
        .and_then(Object::as_reference)
        .map_err(|error| format!("Could not read the PDF page tree: {error}"))?;
    let all_pages = document.get_pages();
    let mut selected = Vec::with_capacity(pages.len());

    for page in pages {
        let page_id = *all_pages
            .get(page)
            .ok_or_else(|| format!("Page {page} does not exist"))?;
        let attributes = INHERITED_PAGE_KEYS
            .iter()
            .map(|key| effective_page_value(document, page_id, key))
            .collect::<Result<Vec<_>, _>>()?;
        selected.push((page_id, attributes));
    }

    {
        let pages_root = document
            .get_dictionary_mut(pages_root_id)
            .map_err(|error| format!("Could not update the PDF page tree: {error}"))?;
        pages_root.set("Type", Object::Name(b"Pages".to_vec()));
        pages_root.set(
            "Kids",
            Object::Array(
                selected
                    .iter()
                    .map(|(page_id, _)| Object::Reference(*page_id))
                    .collect(),
            ),
        );
        pages_root.set("Count", Object::Integer(selected.len() as i64));
    }

    for (page_id, attributes) in selected {
        let page = document
            .get_dictionary_mut(page_id)
            .map_err(|error| format!("Could not update page {page_id:?}: {error}"))?;
        page.set("Parent", Object::Reference(pages_root_id));
        for (key, value) in INHERITED_PAGE_KEYS.iter().zip(attributes) {
            if let Some(value) = value {
                let value = if *key == b"Rotate" && rotate_180 {
                    let rotation = value.as_i64().unwrap_or_default();
                    Object::Integer((rotation + 180).rem_euclid(360))
                } else {
                    value
                };
                page.set(key.to_vec(), value);
            }
        }
    }

    if let Ok(catalog) = document.catalog_mut() {
        catalog.remove(b"Outlines");
        catalog.remove(b"PageMode");
    }
    document.prune_objects();

    let mut output = Vec::new();
    document
        .save_to(&mut output)
        .map_err(|error| format!("Could not create the pass PDF: {error}"))?;
    Ok(output)
}

#[cfg(any(windows, test))]
fn effective_page_value(
    document: &Document,
    page_id: ObjectId,
    key: &[u8],
) -> Result<Option<Object>, String> {
    let mut current = Some(page_id);
    for _ in 0..128 {
        let Some(object_id) = current else {
            break;
        };
        let dictionary = document
            .get_dictionary(object_id)
            .map_err(|error| format!("Could not read the PDF page tree: {error}"))?;
        if let Ok(value) = dictionary.get(key) {
            return Ok(Some(value.clone()));
        }
        current = dictionary
            .get(b"Parent")
            .ok()
            .and_then(|parent| parent.as_reference().ok());
    }
    if matches!(key, b"Rotate") {
        Ok(Some(Object::Integer(0)))
    } else {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{Stream, dictionary};

    fn test_pdf(page_count: u32) -> Vec<u8> {
        let mut document = Document::with_version("1.5");
        let pages_id = document.new_object_id();
        let font_id = document.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let mut kids = Vec::new();

        for page in 1..=page_count {
            let content = format!("BT /F1 24 Tf 72 720 Td (PAGE {page}) Tj ET");
            let content_id = document.add_object(Stream::new(dictionary! {}, content.into_bytes()));
            let page_id = document.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
                "Resources" => dictionary! {
                    "Font" => dictionary! {
                        "F1" => font_id,
                    },
                },
                "Contents" => content_id,
            });
            kids.push(Object::Reference(page_id));
        }

        document.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => kids,
                "Count" => page_count as i64,
            }),
        );
        let catalog_id = document.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        document.trailer.set("Root", Object::Reference(catalog_id));

        let mut output = Vec::new();
        document.save_to(&mut output).unwrap();
        output
    }

    #[test]
    fn extracts_pages_in_requested_order() {
        let mut document = Document::load_mem(&test_pdf(4)).unwrap();
        let output = extract_from_document(&mut document, &[4, 2], false).unwrap();
        let extracted = Document::load_mem(&output).unwrap();
        let contents = extracted
            .page_iter()
            .map(|page_id| extracted.get_page_content(page_id))
            .collect::<Vec<_>>();

        assert_eq!(contents.len(), 2);
        assert!(String::from_utf8_lossy(&contents[0]).contains("PAGE 4"));
        assert!(String::from_utf8_lossy(&contents[1]).contains("PAGE 2"));
    }

    #[test]
    fn can_bake_a_180_degree_second_side_rotation() {
        let mut document = Document::load_mem(&test_pdf(2)).unwrap();
        let output = extract_from_document(&mut document, &[1], true).unwrap();
        let extracted = Document::load_mem(&output).unwrap();
        let page_id = extracted.page_iter().next().unwrap();
        let page = extracted.get_dictionary(page_id).unwrap();

        assert_eq!(page.get(b"Rotate").unwrap().as_i64().unwrap(), 180);
    }
}
