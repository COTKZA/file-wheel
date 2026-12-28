use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use lopdf::{Dictionary, Document, Object, ObjectId};
use rayon::prelude::*;

use crate::naming::{reserve_unique_file_path, unique_dir_in_dir, unique_merged_output_path_in_dir};
use crate::{ConvertError, ConvertOptions};

const INHERITED_PAGE_KEYS: &[&[u8]] = &[b"Resources", b"MediaBox", b"CropBox", b"Rotate"];

/// Check whether `path` has a `.pdf` extension (case-insensitive).
pub fn is_pdf_document(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false)
}

/// Summary returned after splitting a PDF document into single-page PDFs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitPdfReport {
    pub output_dir: PathBuf,
    pub page_count: usize,
}

/// Copy inheritable `/Pages` attributes (`/Resources`, `/MediaBox`, `/CropBox`, `/Rotate`)
/// directly onto `page_dict` so merging into a shared `/Pages` root preserves fonts and page sizes.
fn resolve_inherited_page_attrs(doc: &Document, page_dict: &mut Dictionary) {
    let mut parent_id = page_dict.get(b"Parent").ok().and_then(|o| o.as_reference().ok());
    let mut depth = 0usize;

    while let Some(pid) = parent_id {
        if depth >= 32 {
            break;
        }
        depth += 1;

        let Ok(parent_dict) = doc.get_object(pid).and_then(|o| o.as_dict()) else {
            break;
        };

        for key in INHERITED_PAGE_KEYS {
            if !page_dict.has(key) {
                if let Ok(val) = parent_dict.get(key) {
                    page_dict.set(*key, val.clone());
                }
            }
        }

        parent_id = parent_dict
            .get(b"Parent")
            .ok()
            .and_then(|o| o.as_reference().ok());
    }
}

/// Merge two or more `.pdf` documents into a single PDF while preserving exact page order,
/// inherited page dimensions/resources, fonts, and images.
///
/// Loads and parses input PDFs in parallel using all CPU cores.
pub fn merge_pdfs_with_options(
    inputs: &[PathBuf],
    options: &ConvertOptions,
) -> Result<PathBuf, ConvertError> {
    if inputs.is_empty() {
        return Err(ConvertError::EmptyInput);
    }

    let loaded_docs: Vec<Document> = inputs
        .par_iter()
        .map(|input| {
            if !input.exists() {
                return Err(ConvertError::FileNotFound(input.clone()));
            }
            let doc = Document::load(input)
                .map_err(|e| ConvertError::Decode(format!("failed to read PDF: {e}")))?;
            if doc.is_encrypted() {
                return Err(ConvertError::UnsupportedFormat(
                    "encrypted PDF files are not supported".to_string(),
                ));
            }
            if doc.get_pages().is_empty() {
                return Err(ConvertError::Decode("PDF contains no pages".to_string()));
            }
            Ok(doc)
        })
        .collect::<Result<Vec<_>, _>>()?;

    let mut max_id: u32 = 1;
    let mut ordered_pages: Vec<(ObjectId, Object)> = Vec::new();
    let mut documents_objects: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut combined = Document::with_version("1.5");

    for mut doc in loaded_docs {
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;

        // `doc.get_pages()` is a BTreeMap keyed by 1-based page number, guaranteeing exact visual order.
        let pages_in_order: Vec<ObjectId> = doc.get_pages().into_values().collect();
        for object_id in pages_in_order {
            if let Ok(mut page_obj) = doc.get_object(object_id).cloned() {
                if let Ok(page_dict) = page_obj.as_dict_mut() {
                    resolve_inherited_page_attrs(&doc, page_dict);
                }
                ordered_pages.push((object_id, page_obj));
            }
        }

        documents_objects.extend(doc.objects);
    }

    let mut catalog_object: Option<(ObjectId, Object)> = None;
    let mut pages_object: Option<(ObjectId, Object)> = None;

    for (object_id, object) in &documents_objects {
        match object.type_name().unwrap_or("") {
            "Catalog" => {
                if catalog_object.is_none() {
                    catalog_object = Some((*object_id, object.clone()));
                }
            }
            "Pages" => {
                if pages_object.is_none() {
                    if let Ok(dict) = object.as_dict() {
                        let mut clean_dict = Dictionary::new();
                        clean_dict.set("Type", "Pages");
                        if dict.has(b"MediaBox") {
                            if let Ok(mb) = dict.get(b"MediaBox") {
                                clean_dict.set("MediaBox", mb.clone());
                            }
                        }
                        pages_object = Some((*object_id, Object::Dictionary(clean_dict)));
                    }
                }
            }
            "Page" | "Outlines" | "Outline" => {}
            _ => {
                combined.objects.insert(*object_id, object.clone());
            }
        }
    }

    let (pages_id, mut pages_dict_obj) = pages_object
        .ok_or_else(|| ConvertError::Decode("PDF is missing a /Pages root".to_string()))?;
    let (catalog_id, mut catalog_dict_obj) = catalog_object
        .ok_or_else(|| ConvertError::Decode("PDF is missing a /Catalog root".to_string()))?;

    let mut kids: Vec<Object> = Vec::with_capacity(ordered_pages.len());
    for (object_id, mut object) in ordered_pages {
        if let Ok(dict) = object.as_dict_mut() {
            dict.set("Parent", pages_id);
        }
        combined.objects.insert(object_id, object);
        kids.push(Object::Reference(object_id));
    }

    if let Ok(pages_dict) = pages_dict_obj.as_dict_mut() {
        pages_dict.set("Count", kids.len() as u32);
        pages_dict.set("Kids", kids);
    }
    combined.objects.insert(pages_id, pages_dict_obj);

    if let Ok(catalog_dict) = catalog_dict_obj.as_dict_mut() {
        catalog_dict.set("Pages", pages_id);
        catalog_dict.remove(b"Outlines");
    }
    combined.objects.insert(catalog_id, catalog_dict_obj);

    combined.trailer.set("Root", catalog_id);
    combined.max_id = combined.objects.len() as u32;
    combined.renumber_objects();
    combined.adjust_zero_pages();

    let output = unique_merged_output_path_in_dir(inputs, "pdf", options.output_dir.as_deref())?;
    combined.compress();
    combined
        .save(&output)
        .map_err(|e| ConvertError::Encode(format!("failed to write merged PDF: {e}")))?;

    Ok(output)
}

/// Split every page of a `.pdf` document into individual PDF files inside `<name>_pages\`
/// using all CPU cores in parallel.
pub fn split_pdf_with_options(
    input: &Path,
    options: &ConvertOptions,
) -> Result<SplitPdfReport, ConvertError> {
    if !input.exists() {
        return Err(ConvertError::FileNotFound(input.to_path_buf()));
    }

    let doc = Document::load(input)
        .map_err(|e| ConvertError::Decode(format!("failed to read PDF: {e}")))?;
    if doc.is_encrypted() {
        return Err(ConvertError::UnsupportedFormat(
            "encrypted PDF files are not supported".to_string(),
        ));
    }

    let pages = doc.get_pages();
    let total = pages.len();
    if total == 0 {
        return Err(ConvertError::Decode("PDF contains no pages".to_string()));
    }

    let base_dir = match options.output_dir.as_deref() {
        Some(custom) => {
            fs::create_dir_all(custom)?;
            custom
        }
        None => input.parent().unwrap_or_else(|| Path::new(".")),
    };
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("document");

    let output_dir = unique_dir_in_dir(base_dir, &format!("{stem}_pages"))?;
    fs::create_dir_all(&output_dir)?;

    let width = total.to_string().len().max(2);
    let page_numbers: Vec<u32> = pages.keys().copied().collect();

    page_numbers
        .par_iter()
        .copied()
        .enumerate()
        .try_for_each(|(idx, keep_page)| -> Result<(), ConvertError> {
            let mut single = doc.clone();
            let others: Vec<u32> = page_numbers
                .iter()
                .copied()
                .filter(|&p| p != keep_page)
                .collect();
            if !others.is_empty() {
                single.delete_pages(&others);
            }
            single.prune_objects();
            single.renumber_objects();

            let file_name = format!("{stem}_page_{:0width$}.pdf", idx + 1);
            let out_path = output_dir.join(&file_name);
            single
                .save(&out_path)
                .map_err(|e| ConvertError::Encode(format!("failed to save {file_name}: {e}")))?;
            Ok(())
        })?;

    Ok(SplitPdfReport {
        output_dir,
        page_count: total,
    })
}

fn resolve_inherited_rotate(doc: &Document, page_dict: &Dictionary) -> i64 {
    if let Ok(r) = page_dict.get(b"Rotate").and_then(|o| o.as_i64()) {
        return r;
    }
    let mut parent_id = page_dict
        .get(b"Parent")
        .ok()
        .and_then(|o| o.as_reference().ok());
    let mut depth = 0usize;
    while let Some(pid) = parent_id {
        if depth >= 32 {
            break;
        }
        depth += 1;
        let Ok(parent_dict) = doc.get_object(pid).and_then(|o| o.as_dict()) else {
            break;
        };
        if let Ok(r) = parent_dict.get(b"Rotate").and_then(|o| o.as_i64()) {
            return r;
        }
        parent_id = parent_dict
            .get(b"Parent")
            .ok()
            .and_then(|o| o.as_reference().ok());
    }
    0
}

/// Rotate every page in a `.pdf` document clockwise by `degrees_cw` (e.g. `90`),
/// saving to a non-colliding suffixed copy (`<name>_rot90.pdf`) without modifying the original.
pub fn rotate_pdf_with_options(
    input: &Path,
    degrees_cw: i64,
    options: &ConvertOptions,
) -> Result<PathBuf, ConvertError> {
    if !input.exists() {
        return Err(ConvertError::FileNotFound(input.to_path_buf()));
    }

    let mut doc = Document::load(input)
        .map_err(|e| ConvertError::Decode(format!("failed to read PDF: {e}")))?;
    if doc.is_encrypted() {
        return Err(ConvertError::UnsupportedFormat(
            "encrypted PDF files are not supported".to_string(),
        ));
    }

    let page_ids: Vec<ObjectId> = doc.get_pages().into_values().collect();
    if page_ids.is_empty() {
        return Err(ConvertError::Decode("PDF contains no pages".to_string()));
    }

    for page_id in page_ids {
        let existing_rot = doc
            .get_object(page_id)
            .and_then(|o| o.as_dict())
            .map(|d| resolve_inherited_rotate(&doc, d))
            .unwrap_or(0);
        let new_rot = (existing_rot + degrees_cw).rem_euclid(360);
        if let Ok(page_dict) = doc.get_object_mut(page_id).and_then(|o| o.as_dict_mut()) {
            page_dict.set("Rotate", new_rot);
        }
    }

    let base_dir = match options.output_dir.as_deref() {
        Some(custom) => custom,
        None => input.parent().unwrap_or_else(|| Path::new(".")),
    };
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("document");
    let norm = degrees_cw.rem_euclid(360);
    let candidate = base_dir.join(format!("{stem}_rot{norm}.pdf"));
    let output = reserve_unique_file_path(&candidate)?;

    if let Err(err) = doc.save(&output) {
        let _ = fs::remove_file(&output);
        return Err(ConvertError::Encode(format!("failed to save rotated PDF: {err}")));
    }

    Ok(output)
}
