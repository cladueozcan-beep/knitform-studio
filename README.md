# KnitForm Studio — Stoll `.shp` Kalıp & Ollama Çoklu Ajan Masaüstü Programı

**KnitForm Studio**, düz örme (triko) desinatörleri için **Stoll GKS × Photoshop** görsel arayüz yaklaşımıyla (açık renk tema, şekil/ikon öncelikli tasarım) geliştirilmiş, **Fully-Fashioned (FF)** ve **Knit & Wear (k&w)** destekli, yerel **Ollama** yapay zeka ajanlarına sahip **Tauri v2 + Rust** Windows masaüstü kalıp programıdır.

## Öne Çıkan Özellikler
- **Gerçek Stoll M1plus `.shp` (OLE2 CFB v3 + UTF-16LE) Okuyucu & Yazıcı:** `/Form` (SHX 0.36) + `/MusterBitmap` (24-bit BMP önizleme) konteyneri ile atomik kayıt; ayrıca `.dxf` ve `.csv` dışa aktarım.
- **FF Öncelikli + Knit & Wear (k&w):** 8 hazır görsel şablon (*Bisiklet Yaka, V-Yaka, Reglan, Hırka, Kol, Polo Yaka, K&W Tubular, Eyer Omuz*), k&w `L0/L1` katmanları, crossover bağlantı noktaları ve k&w kuralları.
- **GKS × Photoshop Açık Tema Arayüz:** Sol dikey ikon araç çubuğu, görsel silüet şablon galerisi, geniş beyaz çizim tahtası, şekil üzeri tıklanabilir GKS ölçü okları, `cm ↔ May` (ilmek/basamak) anlık görünüm, `S/M/L/XL` hayalet karşılaştırma ve şematik örgü modül ikonları.
- **Yerel Ollama Çoklu Ajan Sistemi (`localhost:11434`):** *Orkestratör, Kalıp & Basamak Mühendisi, Stoll QA Denetçi, Serileme & Uyum, Gramaj & Süre* ajanları + kanvas üzerinde yeşil **AI Diff Önizleme (`Uygula / İptal`)**. Ollama kapalıyken de yerleşik deterministik motorla çalışır.

## Çalıştırma & Windows `.exe` Derleme

### 1. Yerel Ollama Kurulumu (İsteğe Bağlı ama Önerilen)
```bash
ollama pull qwen2.5:7b
# veya daha yüksek doğruluk için:
ollama pull qwen2.5:14b
```

### 2. Geliştirme Modu (Rust Motoru + Arayüz)
```bash
npm install
# Terminal 1: Rust motor köprüsü
cargo run -p stoll-core --bin stoll-server
# Terminal 2: Arayüz
npm run dev
```

### 3. Windows Masaüstü Uygulaması (`.exe` / `.msi`) Derleme
Windows üzerinde (Rust + Node.js 22 kurulu iken):
```bash
npm install
npm run tauri build
```
Oluşan kurulum/çalıştırılabilir dosyalar `src-tauri/target/release/bundle/` altında yer alır. Ayrıca `.github/workflows/build-windows.yml` ile GitHub Actions üzerinden otomatik Windows derlemesi alınabilir.

### 4. Testler
```bash
cargo test -p stoll-core
npm run build
```

## Format Uyumluluk Notu
Stoll M1plus `.shp` OLE2 CFB v3 / UTF-16LE akış yapısının incelenmesinde açık kaynaklı (MIT) [Stoll-Kalip-Editoru](https://github.com/gokhantr/Stoll-Kalip-Editoru) dokümantasyonundan format referansı olarak yararlanılmıştır.
