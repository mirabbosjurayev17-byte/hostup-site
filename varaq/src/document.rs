//! Ochiq PDF hujjat va uning ustidagi amallar (render, sahifa amallari,
//! qidiruv, belgilash, saqlash, bekor qilish).
//!
//! Koordinatalar haqida: UI sahifadagi joylarni "normallashtirilgan" ko'rinish
//! koordinatalarida ishlatadi — chap-yuqori burchak (0,0), o'ng-past (1,1),
//! sahifa burilishi hisobga olingan holda. PDF ichki koordinatalari
//! (nuqtalarda, chap-past boshlanadi) bilan o'zaro aylantirishni PDFium qiladi.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use pdfium_render::prelude::*;

/// Bekor qilish (undo) tarixida saqlanadigan holatlar soni.
const UNDO_LIMIT: usize = 30;

/// Koordinata aylantirish aniqligi uchun virtual bitmap masshtabi.
const MAP_SCALE: f32 = 8.0;

/// Normallashtirilgan to'rtburchak: 0..1 oralig'ida, chap-yuqoridan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NormRect {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

impl NormRect {
    pub fn from_points(a: (f32, f32), b: (f32, f32)) -> Self {
        Self {
            min_x: a.0.min(b.0),
            min_y: a.1.min(b.1),
            max_x: a.0.max(b.0),
            max_y: a.1.max(b.1),
        }
    }

    pub fn is_tiny(&self) -> bool {
        (self.max_x - self.min_x) < 0.002 || (self.max_y - self.min_y) < 0.002
    }
}

/// Qidiruvda topilgan bitta moslik.
#[derive(Clone, Debug)]
pub struct SearchHit {
    pub page: usize,
    pub rects: Vec<NormRect>,
}

/// Rasm sifatida render qilingan sahifa (RGBA).
pub struct RenderedPage {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// Hujjatni ochishda yuzaga kelishi mumkin bo'lgan holat.
#[derive(Debug)]
pub enum OpenError {
    /// Hujjat parol bilan himoyalangan (yoki parol noto'g'ri).
    NeedsPassword,
    Other(anyhow::Error),
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpenError::NeedsPassword => write!(f, "Hujjat parol bilan himoyalangan"),
            OpenError::Other(e) => write!(f, "{e:#}"),
        }
    }
}

pub struct Document {
    pdfium: &'static Pdfium,
    inner: PdfDocument<'static>,
    path: Option<PathBuf>,
    password: Option<String>,
    dirty: bool,
    /// Har bir o'zgarishda oshadi: UI keshlarini yangilash uchun.
    revision: u64,
    /// Har bir sahifaning ko'rinadigan o'lchami (nuqtalarda, burilish hisobga olingan).
    sizes: Vec<(f32, f32)>,
    undo: Vec<Vec<u8>>,
    redo: Vec<Vec<u8>>,
}

fn is_password_error(e: &PdfiumError) -> bool {
    matches!(
        e,
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError)
    )
}

impl Document {
    /// Fayldan ochadi. Fayl to'liq xotiraga o'qiladi, shuning uchun keyin
    /// aynan shu faylning ustiga xavfsiz saqlash mumkin.
    pub fn open(
        pdfium: &'static Pdfium,
        path: &Path,
        password: Option<&str>,
    ) -> std::result::Result<Self, OpenError> {
        let bytes = std::fs::read(path)
            .with_context(|| format!("Faylni o'qib bo'lmadi: {}", path.display()))
            .map_err(OpenError::Other)?;
        let inner = pdfium
            .load_pdf_from_byte_vec(bytes, password)
            .map_err(|e| {
                if is_password_error(&e) {
                    OpenError::NeedsPassword
                } else {
                    OpenError::Other(anyhow!("PDF ochilmadi: {e}"))
                }
            })?;
        let mut doc = Self {
            pdfium,
            inner,
            path: Some(path.to_path_buf()),
            password: password.map(str::to_owned),
            dirty: false,
            revision: 0,
            sizes: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
        };
        doc.refresh_sizes();
        Ok(doc)
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn title(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Nomsiz.pdf".to_owned())
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn page_count(&self) -> usize {
        self.sizes.len()
    }

    /// Sahifaning ko'rinadigan o'lchami nuqtalarda (1 nuqta = 1/72 dyuym).
    pub fn page_size(&self, index: usize) -> (f32, f32) {
        self.sizes.get(index).copied().unwrap_or((612.0, 792.0))
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn refresh_sizes(&mut self) {
        self.sizes = self
            .inner
            .pages()
            .iter()
            .map(|p| (p.width().value, p.height().value))
            .collect();
    }

    fn page(&self, index: usize) -> Result<PdfPage<'static>> {
        let idx = PdfPageIndex::try_from(index).context("Sahifa raqami juda katta")?;
        self.inner
            .pages()
            .get(idx)
            .map_err(|e| anyhow!("Sahifa {} ochilmadi: {e}", index + 1))
    }

    /// Sahifani berilgan piksel o'lchamida render qiladi.
    pub fn render(&self, index: usize, width_px: u32, height_px: u32) -> Result<RenderedPage> {
        let page = self.page(index)?;
        let config = PdfRenderConfig::new()
            .set_target_size(width_px.max(1) as Pixels, height_px.max(1) as Pixels)
            .render_form_data(true)
            .render_annotations(true);
        let bitmap = page
            .render_with_config(&config)
            .map_err(|e| anyhow!("Render xatosi: {e}"))?;
        Ok(RenderedPage {
            width: bitmap.width() as usize,
            height: bitmap.height() as usize,
            rgba: bitmap.as_rgba_bytes(),
        })
    }

    fn map_config(&self, index: usize) -> PdfRenderConfig {
        let (w, h) = self.page_size(index);
        PdfRenderConfig::new().set_target_size(
            (w * MAP_SCALE).round() as Pixels,
            (h * MAP_SCALE).round() as Pixels,
        )
    }

    /// PDF ichki to'rtburchagini (nuqtalarda) normallashtirilgan ko'rinishga aylantiradi.
    fn pdf_to_norm(&self, page: &PdfPage, index: usize, rect: &PdfRect) -> Option<NormRect> {
        let config = self.map_config(index);
        let (w, h) = self.page_size(index);
        let (vw, vh) = (w * MAP_SCALE, h * MAP_SCALE);
        let a = page
            .points_to_pixels(rect.left(), rect.top(), &config)
            .ok()?;
        let b = page
            .points_to_pixels(rect.right(), rect.bottom(), &config)
            .ok()?;
        Some(NormRect::from_points(
            (a.0 as f32 / vw, a.1 as f32 / vh),
            (b.0 as f32 / vw, b.1 as f32 / vh),
        ))
    }

    /// Normallashtirilgan to'rtburchakni PDF ichki to'rtburchagiga aylantiradi.
    fn norm_to_pdf(&self, page: &PdfPage, index: usize, rect: &NormRect) -> Result<PdfRect> {
        let config = self.map_config(index);
        let (w, h) = self.page_size(index);
        let (vw, vh) = (w * MAP_SCALE, h * MAP_SCALE);
        let px = |v: f32, s: f32| (v * s).round() as Pixels;
        let a = page
            .pixels_to_points(px(rect.min_x, vw), px(rect.min_y, vh), &config)
            .map_err(|e| anyhow!("{e}"))?;
        let b = page
            .pixels_to_points(px(rect.max_x, vw), px(rect.max_y, vh), &config)
            .map_err(|e| anyhow!("{e}"))?;
        let (l, r) = (a.0.value.min(b.0.value), a.0.value.max(b.0.value));
        let (bot, top) = (a.1.value.min(b.1.value), a.1.value.max(b.1.value));
        Ok(PdfRect::new_from_values(bot, l, top, r))
    }

    // ---------------------------------------------------------------- qidiruv

    pub fn search(&self, query: &str, match_case: bool) -> Vec<SearchHit> {
        let mut hits = Vec::new();
        if query.trim().is_empty() {
            return hits;
        }
        let options = PdfSearchOptions::new().match_case(match_case);
        for index in 0..self.page_count() {
            let Ok(page) = self.page(index) else { continue };
            let Ok(text) = page.text() else { continue };
            let Ok(search) = text.search(query, &options) else {
                continue;
            };
            while let Some(segments) = search.find_next() {
                let rects: Vec<NormRect> = segments
                    .iter()
                    .filter_map(|seg| self.pdf_to_norm(&page, index, &seg.bounds()))
                    .collect();
                if !rects.is_empty() {
                    hits.push(SearchHit { page: index, rects });
                }
            }
        }
        hits
    }

    /// Sahifadagi to'liq matn (nusxa olish uchun).
    pub fn page_text(&self, index: usize) -> Result<String> {
        let page = self.page(index)?;
        let text = page.text().map_err(|e| anyhow!("{e}"))?;
        Ok(text.all())
    }

    // ------------------------------------------------------- o'zgartirishlar

    fn snapshot(&self) -> Result<Vec<u8>> {
        self.inner
            .save_to_bytes()
            .map_err(|e| anyhow!("Holatni saqlab bo'lmadi: {e}"))
    }

    fn reload_from(&mut self, bytes: Vec<u8>) -> Result<()> {
        self.inner = self
            .pdfium
            .load_pdf_from_byte_vec(bytes, self.password.as_deref())
            .map_err(|e| anyhow!("Holatni tiklab bo'lmadi: {e}"))?;
        self.refresh_sizes();
        self.revision += 1;
        Ok(())
    }

    /// Har bir o'zgartiruvchi amalni o'raydi: avval holatni undo'ga saqlaydi.
    fn mutate(&mut self, f: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        let before = self.snapshot()?;
        f(self)?;
        self.undo.push(before);
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
        self.refresh_sizes();
        self.revision += 1;
        Ok(())
    }

    pub fn undo(&mut self) -> Result<()> {
        let Some(state) = self.undo.pop() else {
            return Ok(());
        };
        let current = self.snapshot()?;
        self.reload_from(state)?;
        self.redo.push(current);
        self.dirty = true;
        Ok(())
    }

    pub fn redo(&mut self) -> Result<()> {
        let Some(state) = self.redo.pop() else {
            return Ok(());
        };
        let current = self.snapshot()?;
        self.reload_from(state)?;
        self.undo.push(current);
        self.dirty = true;
        Ok(())
    }

    /// Sahifani soat mili bo'yicha `quarter_turns * 90°` ga buradi (manfiy — teskari).
    pub fn rotate(&mut self, index: usize, quarter_turns: i32) -> Result<()> {
        self.mutate(|doc| {
            let mut page = doc.page(index)?;
            let current = match page.rotation().unwrap_or(PdfPageRenderRotation::None) {
                PdfPageRenderRotation::None => 0,
                PdfPageRenderRotation::Degrees90 => 1,
                PdfPageRenderRotation::Degrees180 => 2,
                PdfPageRenderRotation::Degrees270 => 3,
            };
            let next = match (current + quarter_turns).rem_euclid(4) {
                0 => PdfPageRenderRotation::None,
                1 => PdfPageRenderRotation::Degrees90,
                2 => PdfPageRenderRotation::Degrees180,
                _ => PdfPageRenderRotation::Degrees270,
            };
            page.set_rotation(next);
            Ok(())
        })
    }

    pub fn delete_page(&mut self, index: usize) -> Result<()> {
        if self.page_count() <= 1 {
            bail!("Hujjatda kamida bitta sahifa qolishi kerak");
        }
        self.mutate(|doc| {
            doc.page(index)?
                .delete()
                .map_err(|e| anyhow!("Sahifani o'chirib bo'lmadi: {e}"))
        })
    }

    /// Bo'sh sahifa qo'shadi (`after` sahifasidan keyin, o'lchami shu sahifadek).
    pub fn insert_blank_page(&mut self, after: usize) -> Result<()> {
        let (w, h) = self.page_size(after);
        self.mutate(|doc| {
            let at = PdfPageIndex::try_from(after + 1)?;
            doc.inner
                .pages_mut()
                .create_page_at_index(
                    PdfPagePaperSize::Custom(PdfPoints::new(w), PdfPoints::new(h)),
                    at,
                )
                .map_err(|e| anyhow!("Sahifa qo'shib bo'lmadi: {e}"))?;
            Ok(())
        })
    }

    /// Sahifa tartibini o'zgartiradi: `from` sahifasini `to` o'rniga ko'chiradi.
    ///
    /// PDFium'ning yuqori darajadagi API'sida ko'chirish yo'q, shuning uchun
    /// sahifalar kerakli tartibda yangi hujjatga nusxalanadi.
    pub fn move_page(&mut self, from: usize, to: usize) -> Result<()> {
        let count = self.page_count();
        if from >= count || to >= count || from == to {
            return Ok(());
        }
        let mut order: Vec<usize> = (0..count).collect();
        let page = order.remove(from);
        order.insert(to, page);
        self.mutate(|doc| doc.reorder(&order))
    }

    fn reorder(&mut self, order: &[usize]) -> Result<()> {
        let mut fresh = self.pdfium.create_new_pdf().map_err(|e| anyhow!("{e}"))?;
        for (dest, &src) in order.iter().enumerate() {
            fresh
                .pages_mut()
                .copy_page_from_document(
                    &self.inner,
                    PdfPageIndex::try_from(src)?,
                    PdfPageIndex::try_from(dest)?,
                )
                .map_err(|e| anyhow!("Sahifani ko'chirib bo'lmadi: {e}"))?;
        }
        // Yangi hujjat "fresh" self.pdfium'ga bog'langan; baytlar orqali qayta
        // yuklab, tuzilmani bir xil holatga keltiramiz.
        let bytes = fresh.save_to_bytes().map_err(|e| anyhow!("{e}"))?;
        drop(fresh);
        self.inner = self
            .pdfium
            .load_pdf_from_byte_vec(bytes, None)
            .map_err(|e| anyhow!("{e}"))?;
        self.password = None;
        Ok(())
    }

    /// Boshqa PDF fayl sahifalarini `at` pozitsiyasiga qo'shadi (birlashtirish).
    pub fn insert_from_file(&mut self, path: &Path, at: usize) -> Result<usize> {
        let other = self
            .pdfium
            .load_pdf_from_file(path, None)
            .map_err(|e| anyhow!("{}: {e}", path.display()))?;
        let n = other.pages().len();
        if n == 0 {
            bail!("Qo'shilayotgan faylda sahifa yo'q");
        }
        self.mutate(|doc| {
            doc.inner
                .pages_mut()
                .copy_page_range_from_document(&other, 0..=n - 1, PdfPageIndex::try_from(at)?)
                .map_err(|e| anyhow!("Sahifalarni qo'shib bo'lmadi: {e}"))
        })?;
        Ok(n as usize)
    }

    /// Tanlangan sahifalarni alohida yangi PDF faylga chiqaradi.
    pub fn extract_pages(&self, pages: &[usize], path: &Path) -> Result<()> {
        let mut fresh = self.pdfium.create_new_pdf().map_err(|e| anyhow!("{e}"))?;
        for (dest, &src) in pages.iter().enumerate() {
            fresh
                .pages_mut()
                .copy_page_from_document(
                    &self.inner,
                    PdfPageIndex::try_from(src)?,
                    PdfPageIndex::try_from(dest)?,
                )
                .map_err(|e| anyhow!("{e}"))?;
        }
        let bytes = fresh.save_to_bytes().map_err(|e| anyhow!("{e}"))?;
        write_atomic(path, &bytes)
    }

    /// Sahifadagi sohani sariq marker bilan belgilaydi (highlight annotatsiya).
    pub fn add_highlight(&mut self, index: usize, rects: &[NormRect]) -> Result<()> {
        if rects.is_empty() {
            return Ok(());
        }
        self.mutate(|doc| {
            let mut page = doc.page(index)?;
            let pdf_rects = rects
                .iter()
                .map(|r| doc.norm_to_pdf(&page, index, r))
                .collect::<Result<Vec<_>>>()?;
            let bounds = pdf_rects
                .iter()
                .copied()
                .reduce(|a, b| {
                    PdfRect::new_from_values(
                        a.bottom().value.min(b.bottom().value),
                        a.left().value.min(b.left().value),
                        a.top().value.max(b.top().value),
                        a.right().value.max(b.right().value),
                    )
                })
                .expect("bo'sh emas");
            let mut annot = page
                .annotations_mut()
                .create_highlight_annotation()
                .map_err(|e| anyhow!("Belgilash yaratilmadi: {e}"))?;
            for r in &pdf_rects {
                annot
                    .attachment_points_mut()
                    .create_attachment_point_at_end(quad_from_rect(r))
                    .map_err(|e| anyhow!("{e}"))?;
            }
            annot.set_bounds(bounds).map_err(|e| anyhow!("{e}"))?;
            let yellow = PdfColor::new(255, 221, 0, 255);
            annot.set_stroke_color(yellow).map_err(|e| anyhow!("{e}"))?;
            annot.set_fill_color(yellow).map_err(|e| anyhow!("{e}"))?;
            Ok(())
        })
    }

    // ------------------------------------------------------------- saqlash

    pub fn save(&mut self) -> Result<()> {
        let path = self
            .path
            .clone()
            .ok_or_else(|| anyhow!("Fayl yo'li ko'rsatilmagan"))?;
        self.save_as(&path)
    }

    pub fn save_as(&mut self, path: &Path) -> Result<()> {
        let bytes = self.snapshot()?;
        write_atomic(path, &bytes)?;
        self.path = Some(path.to_path_buf());
        self.dirty = false;
        Ok(())
    }
}

/// QuadPoints'ni PDF/Acrobat kutgan tartibda quradi: chap-yuqori, o'ng-yuqori,
/// chap-past, o'ng-past. (`PdfQuadPoints::from_rect` soat miliga teskari
/// tartib beradi va PDFium bunday belgilashni nol kenglikda chizadi.)
fn quad_from_rect(r: &PdfRect) -> PdfQuadPoints {
    let (l, b, rt, t) = (
        r.left().value,
        r.bottom().value,
        r.right().value,
        r.top().value,
    );
    PdfQuadPoints::new_from_values(l, t, rt, t, l, b, rt, b)
}

/// Faylni avval vaqtinchalik nomga yozib, keyin almashtiradi —
/// yozish yarmida uzilsa asl fayl buzilmaydi.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty());
    let name = path
        .file_name()
        .ok_or_else(|| anyhow!("Noto'g'ri fayl nomi"))?;
    let tmp_name = format!(".{}.varaq-tmp", name.to_string_lossy());
    let tmp = match dir {
        Some(d) => d.join(&tmp_name),
        None => PathBuf::from(&tmp_name),
    };
    std::fs::write(&tmp, bytes).with_context(|| format!("Yozib bo'lmadi: {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("Saqlab bo'lmadi: {}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::OnceLock;

    fn pdfium() -> &'static Pdfium {
        static PDFIUM: OnceLock<&'static Pdfium> = OnceLock::new();
        PDFIUM.get_or_init(|| {
            crate::engine::load().expect("PDFium yuklanmadi (scripts/fetch-pdfium.sh)")
        })
    }

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    fn open(name: &str) -> Document {
        Document::open(pdfium(), &fixture(name), None).expect("ochilishi kerak")
    }

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("varaq-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    /// Sahifa sarlavhasidagi raqam ("... - Page N") bo'yicha sahifani aniqlaydi.
    fn page_label(doc: &Document, index: usize) -> String {
        let text = doc.page_text(index).unwrap();
        let start = text.find("Page ").expect("sarlavha bor");
        text[start..]
            .split_whitespace()
            .take(2)
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn opens_and_reports_pages() {
        let doc = open("report.pdf");
        assert_eq!(doc.page_count(), 12);
        let (w, h) = doc.page_size(0);
        assert!(
            (w - 595.0).abs() < 1.0 && (h - 842.0).abs() < 1.0,
            "A4: {w}x{h}"
        );
        assert!(!doc.is_dirty());
    }

    #[test]
    fn password_protected() {
        let path = fixture("secret.pdf");
        assert!(matches!(
            Document::open(pdfium(), &path, None),
            Err(OpenError::NeedsPassword)
        ));
        assert!(matches!(
            Document::open(pdfium(), &path, Some("xato")),
            Err(OpenError::NeedsPassword)
        ));
        let doc = Document::open(pdfium(), &path, Some("1234")).expect("to'g'ri parol");
        assert_eq!(doc.page_count(), 2);
    }

    #[test]
    fn renders_requested_size() {
        let doc = open("report.pdf");
        let img = doc.render(0, 300, 424).unwrap();
        assert_eq!((img.width, img.height), (300, 424));
        assert_eq!(img.rgba.len(), 300 * 424 * 4);
        // Sarlavha paneli ko'k bo'lishi kerak.
        let px = &img.rgba[(10 * 300 + 150) * 4..][..4];
        assert!(px[2] > 150 && px[0] < 80, "ko'k emas: {px:?}");
    }

    #[test]
    fn rotate_swaps_dimensions_and_undo_restores() {
        let mut doc = open("report.pdf");
        let before = doc.page_size(1);
        doc.rotate(1, 1).unwrap();
        let after = doc.page_size(1);
        assert!((after.0 - before.1).abs() < 1.0 && (after.1 - before.0).abs() < 1.0);
        assert!(doc.is_dirty());
        doc.undo().unwrap();
        assert!((doc.page_size(1).0 - before.0).abs() < 1.0);
        doc.redo().unwrap();
        assert!((doc.page_size(1).0 - before.1).abs() < 1.0);
    }

    #[test]
    fn delete_move_and_undo() {
        let mut doc = open("report.pdf");
        doc.delete_page(0).unwrap();
        assert_eq!(doc.page_count(), 11);
        assert_eq!(page_label(&doc, 0), "Page 2");
        doc.undo().unwrap();
        assert_eq!(doc.page_count(), 12);
        assert_eq!(page_label(&doc, 0), "Page 1");

        doc.move_page(0, 2).unwrap();
        let labels: Vec<_> = (0..4).map(|i| page_label(&doc, i)).collect();
        assert_eq!(labels, ["Page 2", "Page 3", "Page 1", "Page 4"]);
        doc.undo().unwrap();
        assert_eq!(page_label(&doc, 0), "Page 1");
    }

    #[test]
    fn last_page_cannot_be_deleted() {
        let mut doc2 = Document::open(pdfium(), &fixture("secret.pdf"), Some("1234")).unwrap();
        doc2.delete_page(0).unwrap();
        assert!(doc2.delete_page(0).is_err());
        assert_eq!(doc2.page_count(), 1);
    }

    #[test]
    fn insert_blank_and_merge() {
        let mut doc = open("report.pdf");
        doc.insert_blank_page(0).unwrap();
        assert_eq!(doc.page_count(), 13);
        assert!(doc.page_text(1).unwrap().trim().is_empty());

        let added = doc.insert_from_file(&fixture("annex.pdf"), 2).unwrap();
        assert_eq!(added, 3);
        assert_eq!(doc.page_count(), 16);
        let (w, h) = doc.page_size(2);
        assert!(w > h, "ilova landshaft bo'lishi kerak");
        assert!(doc.page_text(2).unwrap().contains("annex.pdf - Page 1"));
    }

    #[test]
    fn search_finds_keyword_on_every_page() {
        let doc = open("report.pdf");
        let hits = doc.search("Tashkent", false);
        assert_eq!(hits.len(), 12);
        for hit in &hits {
            for r in &hit.rects {
                assert!(r.min_x >= 0.0 && r.max_x <= 1.0 && r.min_y >= 0.0 && r.max_y <= 1.0);
                assert!(r.min_x < r.max_x && r.min_y < r.max_y);
                // "Line 8" taxminan sahifaning 30% balandligida.
                assert!((0.2..0.4).contains(&r.min_y), "y={}", r.min_y);
            }
        }
        assert!(doc.search("tashkent", true).is_empty());
        assert!(doc.search("   ", false).is_empty());
    }

    #[test]
    fn search_rects_follow_rotation() {
        let mut doc = open("report.pdf");
        doc.rotate(0, 1).unwrap();
        let hit = doc
            .search("Tashkent", false)
            .into_iter()
            .find(|h| h.page == 0)
            .unwrap();
        let r = hit.rects[0];
        // 90° burilganda matn qatori vertikal bo'ladi.
        assert!(r.max_y - r.min_y > r.max_x - r.min_x, "{r:?}");
    }

    #[test]
    fn highlight_persists_after_save() {
        let mut doc = open("report.pdf");
        let hit = doc.search("Tashkent", false).remove(0);
        doc.add_highlight(hit.page, &hit.rects).unwrap();
        let out = tmp("highlight.pdf");
        doc.save_as(&out).unwrap();
        assert!(!doc.is_dirty());

        let reopened = Document::open(pdfium(), &out, None).unwrap();
        let page = reopened.page(0).unwrap();
        let annots: Vec<_> = page.annotations().iter().collect();
        assert_eq!(annots.len(), 1);
        assert_eq!(
            annots[0].annotation_type(),
            PdfPageAnnotationType::Highlight
        );
    }

    #[test]
    fn highlight_is_visibly_rendered() {
        let mut doc = open("report.pdf");
        let area = NormRect {
            min_x: 0.30,
            min_y: 0.50,
            max_x: 0.70,
            max_y: 0.56,
        };
        doc.add_highlight(0, &[area]).unwrap();
        let (w, h) = (400usize, 566usize);
        let img = doc.render(0, w as u32, h as u32).unwrap();
        // Sohadagi piksellarning ko'pchiligi sariq bo'lishi kerak (ko'k kanal past),
        // tashqarisidagi oq fon esa o'zgarmasligi kerak.
        let yellowish = |x0: f32, y0: f32, x1: f32, y1: f32| {
            let (mut yellow, mut total) = (0, 0);
            for y in (y0 * h as f32) as usize..(y1 * h as f32) as usize {
                for x in (x0 * w as f32) as usize..(x1 * w as f32) as usize {
                    let p = &img.rgba[(y * w + x) * 4..][..3];
                    total += 1;
                    if p[0] > 200 && p[1] > 170 && p[2] < 120 {
                        yellow += 1;
                    }
                }
            }
            yellow as f32 / total as f32
        };
        let inside = yellowish(0.32, 0.505, 0.68, 0.555);
        assert!(inside > 0.6, "soha sariq emas: {inside}");
        let outside = yellowish(0.32, 0.60, 0.68, 0.65);
        assert!(
            outside < 0.01,
            "tashqarisi sariq bo'lmasligi kerak: {outside}"
        );
    }

    #[test]
    fn extract_pages_to_new_file() {
        let doc = open("report.pdf");
        let out = tmp("extract.pdf");
        doc.extract_pages(&[4, 0], &out).unwrap();
        let extracted = Document::open(pdfium(), &out, None).unwrap();
        assert_eq!(extracted.page_count(), 2);
        assert_eq!(page_label(&extracted, 0), "Page 5");
        assert_eq!(page_label(&extracted, 1), "Page 1");
    }

    #[test]
    fn save_overwrites_original_safely() {
        let path = tmp("overwrite.pdf");
        std::fs::copy(fixture("report.pdf"), &path).unwrap();
        let mut doc = Document::open(pdfium(), &path, None).unwrap();
        doc.delete_page(11).unwrap();
        doc.save().unwrap();
        let again = Document::open(pdfium(), &path, None).unwrap();
        assert_eq!(again.page_count(), 11);
    }
}
