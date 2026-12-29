use std::path::Path;

pub fn page_count(path: &Path) -> Result<u32, String> {
    let document =
        lopdf::Document::load(path).map_err(|error| format!("Could not open the PDF: {error}"))?;
    let count = document.get_pages().len() as u32;
    if count == 0 {
        Err("No pages found in the PDF".to_string())
    } else {
        Ok(count)
    }
}
