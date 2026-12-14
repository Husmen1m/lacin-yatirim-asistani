# Laçin Yol A — Web Kokpit Kullanma Kılavuzu

Bu kılavuz, **Laçin Yol A — Portföy Karar Destek Kokpiti** uygulamasını başlatma, kendi portföyünüz için yapılandırma, 7 ekranı etkin kullanma ve yeni YouTube videolarıyla Playbook'u güncel tutma adımlarını özetler.

> **Temel Güvenlik İlkeleri (ADR 0002 & ADR 0004):**
> - Uygulama **otomatik al/sat emri göndermez**. Tüm işlemler sizin manuel onayınızla ve aracı kurumunuzda sizin tarafınızdan yapılır.
> - Hesaplamaların tamamı **%100 deterministik Rust çekirdeği** ile ve kuruş/enflasyon sapması olmadan (`Decimal`) yapılır.
> - "Laçin'e Sor" araması **sıfır uydurma** ilkesiyle yalnızca 481 videoluk yerel transkript arşivinden birebir zaman damgalı alıntı getirir.

---

## 1. Uygulamayı Başlatma

### A) Demo Portföy ile Keşfetmek İçin (İlk Kullanım)
PowerShell'de proje klasörüne girip tek komutla başlatın:

```powershell
cd "c:\Users\husey\Desktop\Ai_Projeler\Laçin yol haritası"
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo run -p app -- --config config/demo.toml --seed-demo
```

Tarayıcıda **`http://127.0.0.1:3080`** adresini açın.

- `--seed-demo` yalnızca veritabanı boşsa gerçekçi demo verilerini yükler; uygulamayı kapatıp tekrar açtığınızda mevcut kayıtlarınızı ezmez.
- İnternetsiz/hızlı test için sonuna `--offline` ekleyebilirsiniz.

### B) Kendi Gerçek Portföyünüzle Başlamak İçin
1. `config/demo.toml` dosyasını kopyalayıp örneğin `config/kisisel.toml` oluşturun ve şu alanları kendinize göre düzenleyin:
   - `monthly_net_income_usd`, `monthly_expense_usd`, `freedom_multiplier` (varsayılan `300`)
   - `short_term_emergency_usd`, `opportunity_fund_min_ratio` (`0.25`)
   - `[[watchlist.bist]]` (takip ettiğiniz BIST hisseleri, hedef USD alım bandınız, taban aylık lotunuz)
   - `[[watchlist.funds]]` (9 fonluk TEFAS sepetiniz)
2. Ayrı bir SQLite dosyasıyla (demo verisi olmadan) başlatın:

```powershell
cargo run -p app -- --config config/kisisel.toml --db data/kisisel.sqlite
```

3. İlk açılışta **2. USD Defter** ekranından mevcut nakit kovalarınızı (`cash_ledger`) ve elinizdeki hisselerin/altın/fonların alış lotlarını (`fills`) girin.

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

## 2. Üst Çubuk (Header) ve Genel Kontroller

- **Durum Rozeti (`✓ Audit Geçerli (N) · 481 Video`):**
  - Veritabanındaki `audit_log` SHA-256 hash zincirinin bozulmadığını ve yerel FTS5 arşivinde kaç videonun indekslendiğini gösterir.
- **Tema Değiştirici (`🌙 Karanlık Tema` / `☀️ Aydınlık Tema`):**
  - Varsayılan olarak işletim sistemi temanızı izler; tıklayarak manuel karanlık/aydınlık moda geçebilir, tekrar tıklayarak sistem varsayılanına dönebilirsiniz.
- **Onay Sayacı Rozeti (`6. Onay & audit_log`):**
  - Üzerindeki sayı, manuel kararınızı bekleyen (`PENDING`) teklif kartı adedini gösterir.

---

## 3. 7 Ekranın Kullanım Rehberi

### Ekran 1 — `1. Genel Bakış & FÖ 300×`
Portföyün sağlık panosudur:
- **Net Varlık (USD / TRY):** Nakit kovaları + tüm açık pozisyonların güncel toplamı.
- **300× Finansal Özgürlük İlerleme Çubuğu (`R-10-01`):** `Aylık Gider × 300` hedefine yüzde kaç ulaştığınızı ve mevcut varlığın yıllık **%4 güvenli çekim** karşılığını gösterir.
- **1/3 Yatırılabilir Sepet Dengesi (`R-02-02`):** *Hisse + Fon + BES*, *Reel Varlıklar (Altın/Gümüş/Platin/Eurobond)* ve *Yedek Akçe (Fırsat Fonu)* oranlarını ±%8 tolerans bandına göre denetler.
- **Yedek Akçe & Acil Durum Uyarıları (`R-03-01`, `R-03-02`):** Kısa/uzun acil fon eksiği veya fırsat fonunun %25 altına inmesi halinde uyarı verir.
- **Motor Kurallarını Değerlendir Butonu:** Güncel fiyat ve pozisyonlara göre tüm kuralları çalıştırır, yeni teklif kartlarını üretir ve sizi **Onay Kutusu** ekranına götürür.

### Ekran 2 — `2. USD Defter`
Portföyün **tek doğru kaynağı** (`fills` ve `cash_ledger`) burasıdır:
- **Yeni Gerçekleşen İşlem (Fill) Ekle:** Aracı kurumda gerçekleştirdiğiniz alış veya satışı tarih, sembol, varlık sınıfı, adet, birim fiyat (TRY veya USD), USD/TRY kuru ve isteğe bağlı **4. kolon hedef çarpan** (örn. `3.0`) ile kaydedin. Sistem ilgili nakit kovasından otomatik mahsup yapar ve `audit_log`'a yazar.
- **Nakit Hareketi Ekle:** Aylık tasarruf aktarımı (`DEPOSIT`), Eurobond kuponu (`COUPON_INCOME`), temettü (`DIVIDEND_INCOME`) veya çekim (`WITHDRAWAL`, eksi tutar) kaydedin.
- **Açık Pozisyonlar Tablosu (`R-04-01`, `R-06-02`):**
  - **Nominal Ort. USD** yanında **yıllık %3 USD enflasyonuyla güncellenmiş Reel Ort. USD** maliyetini, gerçek kâr/zararı ve reel çarpanı (`2.5×`, `3.1×`) hesaplar.
  - Kümülatif satış geliriniz toplam reel maliyetinizi aştığında pozisyon otomatik **`SIFIR MALİYET`** rozeti alır.

### Ekran 3 — `3. BIST/USDTRY Radarı`
Dolar bazlı döngü ve teknik tarama ekranıdır (`R-04-03`):
- Her hisse için güncel USD/TL fiyatı, hedef alım bandı, **1Y / 5Y / All zirveye uzaklık**, **EMA 25 / 50 / 100 / 200**, **KAMA** ve 52 haftalık mini trend grafiği yer alır.
- **`Yalnızca Toplama Bölgesi` kutusu:** 5 yıllık zirveden ≥%35 iskontolu, EMA 200 / KAMA veya hedef bandı altında kalan hisseleri tek tıkla süzer.
- **`Verileri Yenile / Kalite Kontrol` butonu:** Online adaptörlerden güncel fiyat dener (çevrimdışıysa yerel önbelleğe düşer) ve eksik/bayat/uç fiyat tespit ederse o sembolü **`GÜVENLİ DURUŞ`** durumuna alıp hatalı sinyal üretimini engeller.

### Ekran 4 — `4. Avcı & Sıfır Maliyet`
Alış ve satış kararları öncesi **etkileşimli hesaplayıcıdır** (veritabanını değiştirmez, senaryo testi yapar):
1. **Avcı-Toplayıcı Kademeli Alış (`R-05-01`):** Hisse seçip güncel USD fiyatı, hedef bandı ve taban aylık lotu girin:
   - Hedefin altında (iskontolu) lot çarpanını artırır (`1.10×`, `1.25×`, `1.40×`, `1.60×`).
   - Hedefin +%30 üstünde **`ALIŞ ENGELLENDİ (0 lot)`** uyarısıyla FOMO alışını kati olarak durdurur.
2. **%10 / %15 / %20 / %25 Satış, Sıfır Maliyet & Sepetten Sepete (`R-06-01..03`):**
   - Açık bir pozisyon ve sıradaki kademeyi seçip (isterseniz test satış fiyatı girerek) ne kadar net USD tahsil edileceğini, **Sıfır Maliyet** eşiğine ulaşılıp ulaşılmadığını ve satıştan gelen nakdin izleme listesindeki en iskontolu hangi hisseye (**Sepetten Sepete**) aktarılabileceğini anında görün.

### Ekran 5 — `5. Fon, BES & Rasyo`
Çoklu varlık disiplin ekranıdır:
- **`XAU/XAG` & `XPT/XAU` Parite Kartları (`R-08-01`, `R-08-02`):** Altın/Gümüş rasyosu (`>=90` izleme, `>=100` Altın→Gümüş, `<=60/50` Gümüş→Altın) ve Platin/Altın rasyosu (`<=0.45` toplama, `>=0.75` çıkış) bantlarını gösterir.
- **9 Fon Aylık Tersine-Düşüş Ağırlıklı Dağıtıcı (`R-07-01`):** Aylık USD bütçenizi girin; o ay daha çok düşen fonlara yüksek, yükselen fonlara düşük ağırlık vererek bütçeyi kuruşuna kadar dağıtır.
- **BES Yönetişimi (`R-07-02`):** 4 hesap çeşitlendirmesini ve **yıllık maks. 3 fon dağılım değişikliği** hakkınızı takip eder; 3 hak dolduğunda yeni değişiklik kaydını otomatik kilitler.
- **Eurobond Kupon Bölüşümü (`R-09-01`):** Gelen USD kupon tutarını girin; anapara erimesini önlemek için zorunlu **%50 yeniden yatırım** ve **maks. %50 harcanabilir** tutarı böler.

### Ekran 6 — `6. Onay & audit_log`
İnsan onaylı karar kapısı ve denetim izidir:
- **Teklif Kartları:** Motorun ürettiği her kartta tetiklenen kural ID'si, videodan birebir alıntı ve **zorunlu psikoloji kontrol soruları** bulunur.
- **Manuel Onayla:** Tüm psikoloji kutucuklarını işaretlemeden onay verilemez. Onayladığınızda kart `APPROVED` olur ve `audit_log`'a yazılır (broker'a otomatik emir gitmez). İşlemi aracı kurumunuzda yaptıktan sonra **2. USD Defter** ekranından gerçekleşen işlem olarak kaydedin.
- **Reddet:** Açılan onay penceresinde zorunlu gerekçenizi yazarak teklifi `REJECTED` yapabilirsiniz; kararınız hash zincirine işlenir.
- **SHA-256 `audit_log` Tablosu:** Tüm nakit, işlem, BES, onay ve ret olaylarının zincir bütünlüğünü (`✓ ZİNCİR GEÇERLİ`) canlı olarak gösterir.

### Ekran 7 — `7. Simülatör & Laçin'e Sor`
- **Tarihsel Strateji Simülatörü:** Başlangıç hisse sermayesi, altın gramı, hedef alım bandı ve taban lotu değiştirip **Tek Seferde Alım (Lump-Sum)** ile **Laçin Yol A (Avcı-Toplayıcı + Sıfır Maliyet + XAU/XAG Parite)** stratejilerini %3 USD enflasyonu, komisyon ve BSMV dahil grafik ve tablo üzerinde kıyaslayın.
- **Playbook 26 Kuralını İncele:** Sağ üstteki butonla `rules/lacin-rules-v1.yaml` içindeki 26 kuralın tamamını ve `sadelestirme_notu` açıklamalarını modal pencerede okuyun.
- **Kanıtlı "Laçin'e Sor" (Yerel FTS5):** Türkçe karakter duyarlı olmadan (`sifir maliyet` veya `sıfır maliyet`) arama yapın veya hızlı etiketlere tıklayın. Sonuçlar yalnızca 481 videodan birebir alıntı, `[MM:SS]` zaman damgası ve tıklanabilir `https://youtu.be/...?t=...` bağlantısı olarak döner.

---

## 4. Önerilen Aylık / Haftalık Yatırımcı Rutini

1. **Haftalık 5 Dakika:** `3. BIST/USDTRY Radarı` → *Verileri Yenile* → Toplama bölgesine giren hisseleri ve `5. Fon, BES & Rasyo` ekranındaki `XAU/XAG` & `XPT/XAU` rasyolarını kontrol edin.
2. **Aylık Alım Günü:**
   - `1. Genel Bakış` → *Motor Kurallarını Değerlendir* butonuna tıklayın.
   - `6. Onay & audit_log` ekranında önerilen teklifleri psikoloji sorularıyla gözden geçirip **Onayla** veya **Reddet** deyin.
   - `5. Fon, BES & Rasyo` ekranında aylık fon bütçenizi hesaplatın.
   - Onayladığınız emirleri aracı kurumunuzda/bankanızda **manuel** gerçekleştirin.
   - Gerçekleşen adet ve fiyatları `2. USD Defter` ekranına işleyin.
3. **Kupon / Satış Sonrası:** Eurobond kuponu geldiğinde `%50/%50` bölüşümünü kontrol edin; kademeli satış yaptığınızda `4. Avcı & Sıfır Maliyet` üzerinden **Sepetten Sepete** aktarımı planlayın.

---

## 5. Yeni Video Geldiğinde Güncelleme Akışı

Kanalda yeni videolar yayınlandığında transkriptleri çekip Playbook Diff raporu almak için:

```powershell
# 1) Yeni videoların transkriptlerini indir
python tools/transkript/sync.py

# 2) Mevcut kurallarla karşılaştırıp insan onaylı Playbook Diff raporu üret
python tools/playbook/diff_sync.py

# 3) docs/playbook/diff-reports/ içindeki raporu inceleyip onayladıklarınızı
#    rules/lacin-rules-v1.yaml dosyasına ekleyin, ardından doğrulayın:
python tools/playbook/verify_rules.py

# 4) Uygulamayı yeniden başlattığınızda yeni videolar RAG indeksine otomatik eklenir.
```

---

## 6. Yedekleme ve Sorun Giderme

- **Yedekleme:** Tüm portföy defteriniz, teklifleriniz ve denetim kaydınız tek dosyadadır (`data/lacin.sqlite` veya kendi `--db` dosyanız). Uygulama kapalıyken bu dosyayı ve `config/*.toml` dosyanızı yedeklemeniz yeterlidir.
- **Port 3080 Doluysa:** `--port 3090` parametresiyle farklı bir portta başlatabilirsiniz.
- **Demo Verisini Sıfırlamak İçin:** Uygulamayı durdurun (`Ctrl+C`), `data/lacin.sqlite*` dosyalarını silip `--seed-demo` ile yeniden başlatın.
