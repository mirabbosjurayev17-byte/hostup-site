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

## Ishga tushirish

Rust (stable) kerak.

```bash
cd varaq
scripts/fetch-pdfium.sh      # PDFium kutubxonasini ./pdfium ga yuklaydi
cargo run -- fayl.pdf
cargo test                   # 13 ta test
```

Windows'da `scripts/fetch-pdfium.sh` Git Bash ichida ishlaydi.

Dastur PDFium kutubxonasini shu joylardan qidiradi: `VARAQ_PDFIUM_DIR`, dastur
fayli yonida, `lib/`, macOS'da `Contents/Frameworks`, `./pdfium/lib`.

Grafik drayver muammosi bo'lsa, OpenGL renderer'ni majburlash mumkin:
`VARAQ_RENDERER=glow`. Odatda dastur o'zi shunga o'tadi.

## Mac va Windows uchun yig'ish

Repodagi `.github/workflows/varaq.yml` har bir push'da quyidagilarni qiladi:

1. Linux'da `fmt`, `clippy` va testlarni ishga tushiradi.
2. Yig'adi va GitHub Actions artifact sifatida yuklaydi:
   - `varaq-macos-arm64.dmg` (Apple Silicon), `varaq-macos-x64.dmg` (Intel Mac);
   - `varaq-windows-x64.zip` (ichida `Varaq.exe` va `pdfium.dll`).

Mac versiyasi Apple Developer sertifikati bilan imzolanmagan, faqat "ad-hoc" imzo
bor. Birinchi marta ochishda ilovani o'ng tugma bilan bosib, **Open** ni tanlash
kerak. Rasmiy imzo va notarizatsiya uchun Apple Developer akkaunti kerak.

## Tuzilishi

```
src/main.rs      ishga tushirish, renderer tanlash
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
