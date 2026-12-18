//! PDFium kutubxonasini topish va yuklash.
//!
//! PDFium — Chromium ichidagi PDF dvigateli. U dinamik kutubxona sifatida
//! dastur bilan birga tarqatiladi (`libpdfium.so`, `libpdfium.dylib`, `pdfium.dll`).

use std::path::PathBuf;

use anyhow::{Result, anyhow};
use pdfium_render::prelude::*;

/// Kutubxonani qidiriladigan papkalar, ustuvorlik tartibida.
fn candidate_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    if let Some(dir) = std::env::var_os("VARAQ_PDFIUM_DIR") {
        dirs.push(PathBuf::from(dir));
    }

    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        dirs.push(exe_dir.to_path_buf());
        dirs.push(exe_dir.join("lib"));
        // macOS .app ichida: Contents/MacOS/varaq -> Contents/Frameworks
        dirs.push(exe_dir.join("../Frameworks"));
    }

    dirs.push(PathBuf::from("."));
    dirs.push(PathBuf::from("pdfium/lib"));
    dirs
}

/// PDFium'ni yuklaydi va dastur oxirigacha yashaydigan havola qaytaradi.
///
/// `PdfDocument<'a>` kutubxonaga bog'langan, shuning uchun uni `'static` qilib
/// qo'yamiz: kutubxona bir marta yuklanadi va jarayon tugaguncha kerak bo'ladi.
pub fn load() -> Result<&'static Pdfium> {
    let mut errors = Vec::new();

    for dir in candidate_dirs() {
        let path = Pdfium::pdfium_platform_library_name_at_path(&dir);
        if !path.exists() {
            continue;
        }
        match Pdfium::bind_to_library(&path) {
            Ok(bindings) => return Ok(Box::leak(Box::new(Pdfium::new(bindings)))),
            Err(e) => errors.push(format!("{}: {e}", path.display())),
        }
    }

    match Pdfium::bind_to_system_library() {
        Ok(bindings) => Ok(Box::leak(Box::new(Pdfium::new(bindings)))),
        Err(e) => {
            errors.push(format!("tizim kutubxonasi: {e}"));
            Err(anyhow!(
                "PDFium kutubxonasi topilmadi.\n{}",
                errors.join("\n")
            ))
        }
    }
}
