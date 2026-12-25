use std::sync::{Arc, Mutex};

use mupdf::{Colorspace, Document as MuPdfDocument, Matrix, MetadataName, TextExtractOptions};
#[derive(Debug, uniffi::Error, thiserror::Error)]
pub enum PdfError {
    #[error("Failed to open document: {msg}")]
    OpenFailed { msg: String },
    #[error("Failed to lock document")]
    LockFailed,
    #[error("Failed to query document: {msg}")]
    QueryFailed { msg: String },
    #[error("Failed to load page: {msg}")]
    LoadPageFailed { msg: String },
    #[error("Failed to render page: {msg}")]
    RenderFailed { msg: String },
    #[error("Failed to extract text: {msg}")]
    ExtractFailed { msg: String },
}

#[derive(uniffi::Record)]
pub struct PdfPageRender {
    pub data: Vec<u8>,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct PdfRect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct PdfPageSize {
    pub width: f32,
    pub height: f32,
}

/// One entry of a document's table of contents.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PdfOutlineEntry {
    pub title: String,
    /// Zero-based target page, or -1 when the entry has no internal target.
    pub page: i32,
    /// Nesting depth, starting at 0 for top-level entries.
    pub depth: i32,
}

struct SendDocument(MuPdfDocument);

unsafe impl Send for SendDocument {}

#[derive(uniffi::Object)]
pub struct PdfHandle {
    doc: Mutex<SendDocument>,
}

#[uniffi::export]
impl PdfHandle {
    #[uniffi::constructor]
    pub fn open(path: String) -> Result<Arc<Self>, PdfError> {
        let doc = MuPdfDocument::open(path.as_str())
            .map_err(|e| PdfError::OpenFailed { msg: e.to_string() })?;
        Ok(Arc::new(Self {
            doc: Mutex::new(SendDocument(doc)),
        }))
    }

    pub fn page_count(&self) -> Result<i32, PdfError> {
        let guard = self.doc.lock().map_err(|_| PdfError::LockFailed)?;
        guard
            .0
            .page_count()
            .map_err(|e| PdfError::QueryFailed { msg: e.to_string() })
    }

    /// Flattened table of contents (outline) with resolved target pages.
    pub fn outline(&self) -> Result<Vec<PdfOutlineEntry>, PdfError> {
        let guard = self.doc.lock().map_err(|_| PdfError::LockFailed)?;
        let outlines = guard
            .0
            .outlines()
            .map_err(|e| PdfError::QueryFailed { msg: e.to_string() })?;
        let mut flat = Vec::new();
        flatten_outline(&outlines, 0, &mut flat);
        Ok(flat)
    }

    pub fn metadata(&self, key: String) -> Result<String, PdfError> {
        let guard = self.doc.lock().map_err(|_| PdfError::LockFailed)?;
        let name = match key.as_str() {
            "format" => MetadataName::Format,
            "encryption" => MetadataName::Encryption,
            "author" => MetadataName::Author,
            "title" => MetadataName::Title,
            "producer" => MetadataName::Producer,
            "creator" => MetadataName::Creator,
            "creation_date" => MetadataName::CreationDate,
            "mod_date" => MetadataName::ModDate,
            "subject" => MetadataName::Subject,
            "keywords" => MetadataName::Keywords,
            _ => {
                return Err(PdfError::QueryFailed {
                    msg: format!("Unknown metadata key: {key}"),
                })
            }
        };
        guard
            .0
            .metadata(name)
            .map_err(|e| PdfError::QueryFailed { msg: e.to_string() })
    }

    pub fn render_page(
        &self,
        page_index: i32,
        target_width: i32,
    ) -> Result<PdfPageRender, PdfError> {
        let guard = self.doc.lock().map_err(|_| PdfError::LockFailed)?;

        if page_index < 0 {
            return Err(PdfError::LoadPageFailed {
                msg: format!("Page index {page_index} out of range"),
            });
        }

        let page = guard
            .0
            .load_page(page_index)
            .map_err(|e| PdfError::LoadPageFailed { msg: e.to_string() })?;

        let bounds = page
            .bounds()
            .map_err(|e| PdfError::QueryFailed { msg: e.to_string() })?;
        let page_width = bounds.width();
        let _page_height = bounds.height();

        let scale = if target_width > 0 && page_width > 0.0 {
            target_width as f32 / page_width
        } else {
            150.0 / 72.0
        };

        let matrix = Matrix::new_scale(scale, scale);

        let pixmap = page
            .to_pixmap(&matrix, &Colorspace::device_rgb(), true, false)
            .map_err(|e| PdfError::RenderFailed { msg: e.to_string() })?;

        let width = pixmap.width() as i32;
        let height = pixmap.height() as i32;
        let data = pixmap.samples().to_vec();

        Ok(PdfPageRender {
            data,
            width,
            height,
        })
    }

    pub fn extract_text(&self, page_index: i32) -> Result<String, PdfError> {
        let guard = self.doc.lock().map_err(|_| PdfError::LockFailed)?;

        let page = guard
            .0
            .load_page(page_index)
            .map_err(|e| PdfError::LoadPageFailed { msg: e.to_string() })?;

        page.text(TextExtractOptions::default())
            .map_err(|e| PdfError::ExtractFailed { msg: e.to_string() })
    }

    /// Heights of the first `count` pages at `target_width`, computed from page
    /// bounds without rasterizing pixmaps. Used for fast scroll-position math.
    pub fn page_heights(&self, count: i32, target_width: i32) -> Result<Vec<f32>, PdfError> {
        let guard = self.doc.lock().map_err(|_| PdfError::LockFailed)?;
        let page_count = guard
            .0
            .page_count()
            .map_err(|e| PdfError::QueryFailed { msg: e.to_string() })?;
        let count = count.clamp(0, page_count) as usize;
        let mut heights = Vec::with_capacity(count);
        for i in 0..count {
            let page = guard
                .0
                .load_page(i as i32)
                .map_err(|e| PdfError::LoadPageFailed { msg: e.to_string() })?;
            let bounds = page
                .bounds()
                .map_err(|e| PdfError::QueryFailed { msg: e.to_string() })?;
            let height = if bounds.width() > 0.0 && target_width > 0 {
                bounds.height() * (target_width as f32 / bounds.width())
            } else {
                bounds.height()
            };
            heights.push(height);
        }
        Ok(heights)
    }

    pub fn page_size(&self, page_index: i32) -> Result<PdfPageSize, PdfError> {
        let guard = self.doc.lock().map_err(|_| PdfError::LockFailed)?;
        let page = guard
            .0
            .load_page(page_index)
            .map_err(|e| PdfError::LoadPageFailed { msg: e.to_string() })?;
        let bounds = page
            .bounds()
            .map_err(|e| PdfError::QueryFailed { msg: e.to_string() })?;
        Ok(PdfPageSize {
            width: bounds.width(),
            height: bounds.height(),
        })
    }

    /// Find text matches on a page, returning bounding rectangles in PDF page coordinates.
    pub fn search_page(
        &self,
        page_index: i32,
        needle: String,
        hit_max: i32,
    ) -> Result<Vec<PdfRect>, PdfError> {
        let guard = self.doc.lock().map_err(|_| PdfError::LockFailed)?;
        let page = guard
            .0
            .load_page(page_index)
            .map_err(|e| PdfError::LoadPageFailed { msg: e.to_string() })?;
        let max = if hit_max <= 0 { 500 } else { hit_max as u32 };
        let quads = page
            .search(&needle, max)
            .map_err(|e| PdfError::QueryFailed { msg: e.to_string() })?;
        let mut rects = Vec::new();
        for i in 0..quads.len() {
            if let Some(q) = quads.get(i) {
                let x0 = q.ul.x.min(q.ur.x).min(q.ll.x).min(q.lr.x);
                let y0 = q.ul.y.min(q.ur.y).min(q.ll.y).min(q.lr.y);
                let x1 = q.ul.x.max(q.ur.x).max(q.ll.x).max(q.lr.x);
                let y1 = q.ul.y.max(q.ur.y).max(q.ll.y).max(q.lr.y);
                rects.push(PdfRect { x0, y0, x1, y1 });
            }
        }
        Ok(rects)
    }
}

/// Best-effort full-text extraction for import-time FTS indexing.
/// Returns `None` when the mime type has no extractable text, or extraction
/// fails (in which case importing should still succeed).
fn flatten_outline(entries: &[mupdf::Outline], depth: i32, out: &mut Vec<PdfOutlineEntry>) {
    for entry in entries {
        out.push(PdfOutlineEntry {
            title: entry.title.clone(),
            page: entry
                .dest
                .map(|dest| dest.loc.page_number as i32)
                .unwrap_or(-1),
            depth,
        });
        flatten_outline(&entry.down, depth + 1, out);
    }
}

pub fn extract_document_text(path: &str, mime: &str) -> Option<String> {
    if mime.starts_with("text/") || mime.contains("markdown") {
        return std::fs::read_to_string(path).ok();
    }
    let is_mupdf = mime.contains("pdf")
        || mime.contains("epub")
        || mime.contains("mobipocket")
        || mime.contains("fictionbook");
    if !is_mupdf {
        return None;
    }
    let handle = PdfHandle::open(path.to_string()).ok()?;
    let page_count = handle.page_count().ok()?;
    if page_count <= 0 {
        return None;
    }
    let is_pdf = mime.contains("pdf");
    let mut out = String::new();
    for page in 0..page_count {
        if let Ok(text) = handle.extract_text(page) {
            if !text.trim().is_empty() {
                out.push_str(&text);
                out.push('\n');
            }
        }
        // PDFs use stable page numbers; reflowable formats use section markers so
        // viewer navigation can target sections.
        if is_pdf {
            out.push_str(&format!("[PAGE={}]\n", page + 1));
        } else {
            out.push_str(&format!("[SECTION={}]\n", page + 1));
        }
    }
    if out.trim().is_empty() {
        None
    } else {
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_text_file() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("note.txt");
        std::fs::write(&path, "alpha beta gamma").unwrap();
        let text = extract_document_text(&path.to_string_lossy(), "text/plain").unwrap();
        assert!(text.contains("beta"));
    }

    #[test]
    fn test_extract_text_markdown_mime() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("note.md");
        std::fs::write(&path, "# Heading\nbody word").unwrap();
        let text = extract_document_text(&path.to_string_lossy(), "text/markdown").unwrap();
        assert!(text.contains("body word"));
    }

    #[test]
    fn test_extract_text_non_text_mime_returns_none() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("photo.png");
        std::fs::write(&path, [0u8; 32]).unwrap();
        assert!(extract_document_text(&path.to_string_lossy(), "image/png").is_none());
        assert!(
            extract_document_text(&path.to_string_lossy(), "application/vnd.comicbook+zip")
                .is_none()
        );
    }

    #[test]
    fn test_page_heights_match_rendered_aspect_ratio() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("mini.epub");
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../gui/test_resources/mini.epub"),
            &path,
        )
        .unwrap();
        let handle = PdfHandle::open(path.to_string_lossy().to_string()).unwrap();
        let count = handle.page_count().unwrap();
        let target = 880;
        let heights = handle.page_heights(count, target).unwrap();
        assert_eq!(heights.len(), count as usize);
        for i in 0..count {
            let rendered = handle.render_page(i, target).unwrap();
            assert!(
                (heights[i as usize] - rendered.height as f32).abs() <= 1.0,
                "page {i}: bounds {} vs rendered {}",
                heights[i as usize],
                rendered.height
            );
        }
        assert!(handle.page_heights(999, target).unwrap().len() == count as usize);
    }

    #[test]
    fn test_extract_text_missing_file_returns_none() {
        assert!(extract_document_text("/nonexistent/file.pdf", "application/pdf").is_none());
        assert!(extract_document_text("/nonexistent/file.txt", "text/plain").is_none());
    }
}
