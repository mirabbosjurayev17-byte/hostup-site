# Varaq

Mac va Windows uchun PDF ko'ruvchi va muharrir. Rust'da yozilgan, interfeysi
[egui](https://github.com/emilk/egui) asosida, PDF dvigateli — [PDFium](https://pdfium.googlesource.com/pdfium/)
(Chrome ichidagi PDF dvigateli).

## v0.1 imkoniyatlari

| Bo'lim | Nima qila oladi |
|---|---|
| Ko'rish | Uzluksiz aylantirish, sahifa eskizlari, masshtab (Ctrl + g'ildirak, Ctrl +/−/0, "kenglik bo'yicha"), sahifa raqamiga o'tish |
| Ochish | Fayl dialogi, oynaga sudrab tashlash, buyruq qatori, parolli PDF |
| Sahifalar | Burish, o'chirish, yuqoriga/pastga surish, bo'sh sahifa qo'shish, boshqa PDF'ni qo'shish (birlashtirish), sahifani alohida PDF qilib saqlash |
| Matn | Qidirish (katta-kichik harf farqi bilan/siz), natijalar orasida yurish, sahifa matnini nusxalash |
| Izohlar | Sariq marker bilan belgilash (sudrab yoki barcha qidiruv natijalarini) |
| Tahrir | Bekor qilish / qaytarish (30 qadam), xavfsiz saqlash (yozish uzilsa asl fayl buzilmaydi) |

### Klaviatura

| Tugma | Amal |
|---|---|
| Ctrl/⌘ + O | Ochish |
| Ctrl/⌘ + S, Ctrl/⌘ + Shift + S | Saqlash, boshqa nomda saqlash |
| Ctrl/⌘ + Z, Ctrl/⌘ + Shift + Z (yoki Ctrl + Y) | Bekor qilish, qaytarish |
| Ctrl/⌘ + F, Enter / Shift + Enter | Qidirish, keyingi/oldingi natija |
| Ctrl/⌘ + = / − / 0 | Kattalashtirish, kichiklashtirish, 100% |
| PageUp / PageDown / Home / End | Sahifalar bo'ylab harakat |
| Esc | Qidiruvni yopish / tanlash asbobiga qaytish |

## O'rnatish

Tayyor fayllar [Releases](../../releases) bo'limida:

- **macOS** (Apple Silicon va Intel, macOS 11+): `Varaq-<versiya>-macos.pkg` installer yoki `.dmg`.
- **Windows** (x64): `Varaq-<versiya>-windows-x64.zip`.

Ilova Apple Developer sertifikati bilan imzolanmagan. Shuning uchun macOS birinchi
ochishda uni to'xtatadi. *System Settings → Privacy & Security* bo'limida pastda
**Open Anyway** tugmasini bosing va faylni qayta oching. Bu bir marta qilinadi.

## Dasturchilar uchun

Rust (stable) kerak.

```bash
scripts/fetch-pdfium.sh      # PDFium kutubxonasini ./pdfium ga yuklaydi
cargo run -- fayl.pdf
cargo test                   # 13 ta test
scripts/package-macos.sh     # faqat Mac'da: dist/ ichida .app, .dmg, .pkg
```

Windows'da skriptlar Git Bash ichida ishlaydi.

Dastur PDFium kutubxonasini shu joylardan qidiradi: `VARAQ_PDFIUM_DIR`, dastur
fayli yonida, `lib/`, macOS'da `Contents/Frameworks`, `./pdfium/lib`.

Grafik drayver muammosi bo'lsa, OpenGL renderer'ni majburlash mumkin:
`VARAQ_RENDERER=glow`. Odatda dastur o'zi shunga o'tadi.

## Yig'ish va release

`.github/workflows/build.yml` har bir push'da Linux'da `fmt`, `clippy` va testlarni
ishga tushiradi, keyin macOS (`.dmg` + `.pkg`) va Windows (`.zip`) fayllarini yig'adi.
Ular Actions artifact sifatida yuklanadi.

`v*` ko'rinishidagi tag push qilinsa (masalan `git tag v0.1.1 && git push --tags`),
shu fayllar bilan avtomatik GitHub Release yaratiladi. Versiya `Cargo.toml` dan olinadi.

## Tuzilishi

```
src/main.rs      ishga tushirish, renderer tanlash, oyna ikonkasi
src/engine.rs    PDFium kutubxonasini topish va yuklash
src/document.rs  hujjat modeli: render, sahifa amallari, qidiruv, belgilash, undo, saqlash + testlar
src/app.rs       interfeys
```

## Ma'lum cheklovlar va keyingi qadamlar

- Sahifalar tartibini o'zgartirish hujjatni qayta yig'adi: bunda xatcho'plar
  (bookmarks) va hujjat metama'lumotlari yo'qoladi. Tuzatish rejalashtirilgan.
- macOS'da Finder'dan "Open With" orqali ochish hali ulanmagan: hozircha dialog
  yoki sudrab tashlash bilan ochiladi.
- Undo butun hujjatning nusxasini xotirada saqlaydi. Juda katta fayllarda
  ko'p xotira ishlatadi.
- Rejada: matnni sichqoncha bilan tanlash, matn va rasm qo'shish, imzo,
  shakllarni (form) to'ldirish, OCR, PDF'ni Word/rasmga eksport,
  sahifalarni eskizlar orasida sudrab tartiblash, ko'p tilli interfeys (uz/ru/en).
