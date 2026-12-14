# YouTube Transkript Aracı

Kanal videolarını resmî YouTube Data API v3 ile listeler, video indirmeden Gemini API üzerinden **ses + düşük FPS görüntü (`fps: 0.2`)** ile 30-60 saniyelik anlamlı paragraflar, tıklanabilir zaman damgaları ve ekran paylaşımı notları (`🖥️ Ekran`) çıkarır.

## Çalışma düzeni

- **Günlük hedef:** En fazla **40 video** (ücretsiz katmanın 8 saatlik günlük sınırını aşmamak için ayrıca 7.5 saat koruması var).
- **Sıra:** En yeni videodan eskiye (`--order newest`).
- **Ekran paylaşımı:** Ekranda grafik, tablo, Excel, indikatör veya rakam gösterildiğinde ilgili paragrafın altına `> **🖥️ Ekran:** ...` kutusu eklenir; listede o video `Metin 🖥️` olarak işaretlenir.
- **5'li kalite kontrol döngüsü:** Her 5 videoda bir transkriptler telaffuz kaymalarına karşı kontrol edilir, varsa düzeltilir ve yeni terimler `tools/transkript/terimler.txt` sözlüğüne eklenir.
- **Yeni videolar:** Kanalda yeni video yayınlandığında aynı komut çalıştırılır; sadece yeniler eklenir, `[x]` okundu işaretleri ve kişisel notlar korunur.

## Dosyalar

- **`tools/transkript/terimler.txt`** — Prompt'a otomatik yüklenen kanal ve finans terimleri sözlüğü.
- **`kaynaklar/lacin-arikan/00-liste.md`** — Tüm videoların tablosu (`🖥️` ekran paylaşımı göstergesi ve `[ ]` okundu kutusu dahil).
- **`kaynaklar/lacin-arikan/<tarih>_<id>_<baslik>.md`** — Her video için okunabilir transkript + `🖥️ Ekran` notları + kişisel not alanı.
- **`data/sources/lacin-arikan/<id>.json`** — `docs/05-strateji-ve-llm.md` şemasıyla uyumlu makine-okunur kayıt + `sha256` özeti.

## Komutlar

```powershell
# 5 videoluk kontrollü parti (önerilen — her 5'lide metin kontrolü yapılır)
python tools/transkript/sync.py --limit 5

# Kataloğu yenilemeden sonraki 5 video
python tools/transkript/sync.py --limit 5 --no-refresh

# Günlük 40 video sınırı ile çalıştır
python tools/transkript/sync.py

# Kritik bir grafik/tablo anına yakından bak (0.5 fps ayrıntılı ekran okuma)
python tools/transkript/sync.py --video-id dckPsRKvd6Q --zoom 02:00-03:00

# JSON'da düzeltme yaptıktan sonra Markdown ve SHA-256'yı eşitle
python tools/transkript/sync.py --sync-md

# Sadece video listesini güncelle
python tools/transkript/sync.py --catalog-only
```
