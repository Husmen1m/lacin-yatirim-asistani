# Laçin Yatırım Asistanı — Nasıl Kullanılır? (Son Kullanıcı Rehberi)

> **Önemli Not & Bağımsızlık Feragatnamesi:**
> - Bu uygulama **Laçin Arıkan ile bağlantılı resmi bir ürün değildir**; halka açık içeriklerden esinlenen bağımsız ve kişisel bir karar destek aracıdır.
> - Yatırım tavsiyesi değildir ve **otomatik alım-satım emri göndermez**. Tüm verileriniz yalnızca kendi bilgisayarınızda (`SQLite`) saklanır.
> - Canlı piyasa verileri (Yahoo Finance / Google News RSS) yalnızca kişisel eğitim amaçlı çekilir; `DEXTER_DIR` entegrasyonu opsiyonel harici kurulumdur (bu depo Dexter kaynak kodunu içermez).

---

## 1. Laçin Ne İşe Yarar?

Laçin, duygusal (FOMO/panik) kararları önlemek için tasarlanmış yerel bir **yatırım karar destek kokpitidir**:
- İstediğiniz **BIST** veya **ABD** hissesini yazarsınız; sistem canlı fiyat, dolar bazlı 5 yıllık grafik, temel bilanço rasyoları ve güncel haberleri çeker.
- **Laçin** hisseyi Yol A kurallarına göre (dolar zirvesinden iskonto, `EMA200`, Avcı-Toplayıcı, Yedek Akçe) değerlendirir.
- **Dexter** aynı hisseye Buffett/Munger temel değerleme gözüyle bakar ve canlı web araştırması yapar.
- İki görüş yan yana gelir; **son kararı her zaman siz verirsiniz**.

---

## 2. İlk Kurulum ve Başlatma

### Gereksinimler
- **Rust** (`1.78+`) ve **Node.js** (`20+`)
- *(Opsiyonel)* Yapay zeka yorumları için `.env.example` dosyasını `.env` olarak kopyalayıp `GEMINI_API_KEY` ekleyebilirsiniz. Anahtar olmadan da tüm hesaplamalar, canlı piyasa verileri ve deterministik analiz çalışır.

### Adım 1 — Web Arayüzünü Derleyin (İlk seferde bir kez)
```bash
cd web
npm ci
npm run build
cd ..
```

### Adım 2 — Uygulamayı Başlatın

**Önce demo portföyle tanımak için:**
```bash
cargo run -p app -- --config config/demo.toml --seed-demo
```

**Kendi temiz portföyünüzle başlamak için (hazır hisse olmadan):**
```bash
cp config/lacin.example.toml config/kisisel.toml
cargo run -p app -- --config config/kisisel.toml --db data/kisisel.sqlite
```

Ardından tarayıcınızda **`http://127.0.0.1:3080`** adresini açın.

### Kullanışlı Başlatma Parametreleri
| Parametre | Varsayılan | Açıklama |
| :--- | :--- | :--- |
| `--config` | `config/demo.toml` | Profil, hedef ve izleme listesi TOML dosyası |
| `--db` | `data/lacin.sqlite` | Tüm portföy, teklif, audit ve RAG verisinin tutulduğu tek SQLite dosyası |
| `--port` | `3080` | Web arayüzü portu |
| `--host` | `127.0.0.1` | Yalnızca kendi bilgisayarınızdan erişim için yerel adres |
| `--seed-demo` | `false` | Boş veritabanına demo portföy ve 5 yıllık bar verisi yükler |
| `--offline` | `false` | Dış piyasa isteklerini kapatıp yalnızca yerel önbelleği kullanır |

---

## 3. Günlük Kullanım — Bir Hisseyi Nasıl Değerlendirirsiniz?

Uygulama doğrudan **Asistan (Laçin + Dexter)** ekranıyla açılır. Ekranın en üstündeki **Canlı Piyasa Bandı** anlık `USD/TRY`, `BIST 100`, `S&P 500`, `Ons/Gram Altın`, `Gümüş`, `Platin` ve pariteleri gösterir.

1. **Hisse Kodunu Yazın:** BIST (`THYAO`, `EREGL`, `BIMAS`...) veya ABD (`AAPL`, `MSFT`...) kodunu girin. Piyasa varsayılan olarak otomatik algılanır.
2. **İsterseniz Özel Sorunuzu Ekleyin:** Örn. *"Bu fiyattan uzun vadede kademeli toplanır mı, temel riski nedir?"*
3. **Hisseyi Değerlendir (Laçin + Dexter)** butonuna tıklayın (~10–20 saniye içinde sonuç gelir).
4. **Sonucu 4 Bölümde Okuyun:**
   - **Canlı Fiyat & Bilanço Özeti:** Dolar/TL fiyatı, günlük `%` değişim, hacim, `F/K`, `İleri F/K`, `PD/DD`, `FD/FAVÖK`, `ROE`, `FCF` ve analist hedef fiyatı.
   - **4'lü Laçin Kriterleri Şeridi:**
     1. *5Y USD Zirve İskontosu:* Hisse dolar bazında 5 yıllık zirvesinden ne kadar iskontolu?
     2. *USD EMA200 Konumu:* Fiyat uzun vadeli dolar ortalamasının altında mı?
     3. *Avcı-Toplayıcı Durumu:* Toplama Bölgesi'nde mi, yoksa `+%30` FOMO engeline mi takılıyor?
     4. *Yedek Akçe:* Portföyünüzdeki nakit rezervi `%25` güvenli sınırının üstünde mi?
   - **Ortak Öneri & Yan Yana Görüşler:** Kısa vade ve uzun vade (5+ yıl) ortak değerlendirmesi, uzlaşı/ayrışma maddeleri, ardından **Laçin** ve **Dexter** kartları (Dexter kartının altında tam araştırma raporunu açabilirsiniz).
   - **Son Karar Sende:** İsterseniz lot miktarını ve kendi notunuzu yazıp *Kademeli Alış/Satış Teklifi Oluştur* veya *İzlemede Tut / Pas Geç* diyebilirsiniz.

---

## 4. Aylık Portföy Rutini (Diğer Ekranlar)

| Ekran | Ne Zaman ve Nasıl Kullanılır? |
| :--- | :--- |
| **Genel Bakış** | Ayda bir net varlığınızı (USD/TRY), `300×` Finansal Özgürlük ilerlemenizi, `1/3` sepet dengenizi (Hisse/Fon, Reel Varlık, Yedek Akçe) ve acil fon uyarılarını kontrol edin. |
| **USD Defter** | Nakit yatırma/çekme ve gerçekleşen alım-satım işlemlerinizi buraya girin. Çekim (`WITHDRAWAL`) tutarları otomatik eksi işlenir. Sistem yıllık `%3` USD enflasyonlu reel maliyetinizi ve **Sıfır Maliyet** durumunuzu otomatik hesaplar. |
| **Fırsat Radarı** | Kendi takip listenizi (`BIST`/`ABD`) oluşturun; dolar bazlı zirve/dip uzaklığına ve `EMA/KAMA` seviyelerine göre **Toplama Bölgesi**'ne giren hisseleri tek tabloda süzün. |
| **Avcı & Sıfır Maliyet** | Alım yapmadan önce düşüşe göre kademeli lot önerisini hesaplayın; yükselen hisselerde `%10 / %15 / %20 / %25` kademeli satışla anaparayı kurtarma (Sıfır Maliyet) simülasyonu yapın. |
| **Fon, BES & Rasyo** | Aylık fon bütçenizi düşen fonlara daha yüksek ağırlık verecek şekilde bölün, BES yıllık `3` değişiklik sınırını takip edin, canlı `XAU/XAG` ve `XPT/XAU` parite bölgelerine bakın. |
| **Onay & Audit** | Asistan'dan veya motordan oluşan teklifleri psikoloji kontrol sorularını onaylayarak kaydedin. Tüm kararlarınız değiştirilemez SHA-256 `audit_log` zincirinde saklanır. |
| **Simülatör & RAG** | Tek seferde alım ile kademeli stratejiyi tarihsel olarak kıyaslayın; yerel transkript arşivi eklediyseniz anahtar kelimeyle arama yapın. |

---

## 5. Kısa Altın Kurallar

- **Tek seferde tüm parayla girmeyin:** Kademeli alış ve en az `%25` yedek akçe disiplini sistemin temelidir.
- **Kısa vade uyarısını dikkate alın:** Kısa vade yorumları bilgi amaçlıdır; sistem 5+ yıllık dolar bazlı değer artışı üzerine kuruludur.
- **İnternet yokken de çalışır:** Komut sonuna `--offline` eklerseniz tüm defter ve hesaplamalar yerel önbellekle çalışmaya devam eder.
- **Yeni videolarla Playbook güncellemesi (Opsiyonel):** Kendi transkript arşivinizi güncellediğinizde `python tools/transkript/sync.py` ardından `python tools/playbook/diff_sync.py` ile kural farkı raporu üretebilirsiniz.
