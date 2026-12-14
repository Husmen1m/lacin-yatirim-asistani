# 02 — Yol Haritası

> Tek kişi, yarı zamanlı (~15-20 saat/hafta) varsayımıyla. Süreler tahmindir; **çıkış kriteri** sağlanmadan sonraki faza geçilmez.

---

## Faz 0 — Kapsam, ilkeler ve sınırlar (1 hafta)

Amaç: yazmadan önce "ne yapmayacağım"ı netleştirmek.

### Görevler
- [ ] Bu doküman setini oku, sana uymayan varsayımları işaretle.
- [ ] **Risk beyanı** yaz: bu araca ayırabileceğin toplam sermaye, tek işlem üst sınırı, günlük/aylık maksimum kayıp.
- [ ] **Evren** belirle: BIST30 mu, BIST100 mü, tüm BIST mi, belirli sektörler mi? (Likidite filtresi: min. günlük hacim.)
- [ ] **Zaman ufku** belirle: günlük (swing) / haftalık / orta vade. Bu, bar frekansını ve veri ihtiyacını belirler.
- [ ] Güvendiğin kaynak(lar)ı listele: kanal adı, video linki, iddia edilen strateji, hangi enstrüman/piyasa için anlatıldığı.
- [ ] "Başarı" tanımını yaz: örn. "3 yıllık backtest'te max drawdown < %20, yıllık Sharpe > 0.8, işlem maliyeti sonrası pozitif."
- [ ] Yasal/etik kontrol: veri lisansları, YouTube kullanım şartları.

### Çıktı
`docs/00-kapsam.md` — tek sayfa, imzalanmış gibi net.

### Çıkış kriteri
Tek işlem üst sınırı ve günlük kayıp limiti **sayı olarak** yazılmış olacak. ("Makul" gibi ifadeler kabul edilmez.)

---

## Faz 1 — İskelet, veri ve defter (3 hafta)

Amaç: hiçbir strateji olmadan, **güvenilir veri + doğru defter** altyapısı.

### Hafta 1 — Workspace ve domain
- [ ] `cargo workspace` kur, crate iskeletlerini oluştur.
- [ ] `domain`: `Money`, `Quantity`, `Symbol`, `Bar`, `Instrument`, `MarketClock`, hata tipleri.
- [ ] Birim testleri: para yuvarlama, lot yuvarlama, tick size'a oturtma.
- [ ] `docker-compose` ile PostgreSQL + nesne depolama (MinIO).
- [ ] `sqlx` migrasyonları: `instruments`, `market_calendar`, `bars`.

### Hafta 2 — Veri hattı
- [ ] `data::PriceSource` trait'i + en az **iki** implementasyon (bkz. `04-bist-veri-ve-emir.md`).
- [ ] Ham veriyi **değiştirmeden** sakla (`raw/`), normalize edilmiş hali ayrı tabloya yaz.
- [ ] Veri kalite kontrolü: eksik bar, sıfır hacim, OHLC tutarsızlığı, aşırı fiyat sıçraması, split/düzeltme şüphesi.
- [ ] `market_calendar` doldur: 3 yıllık geçmiş + gelecek 6 ay.
- [ ] Kurumsal aksiyonlar (bedelsiz, temettü, bölünme) tablosu ve fiyat düzeltme (adjusted close) mantığı.
- [ ] Idempotent ingest: aynı günü iki kez çekmek veriyi bozmaz.

### Hafta 3 — Defter ve doğrulama
- [ ] `cash_ledger` + `fills` → pozisyon türetme.
- [ ] Paper broker: piyasa/lmt emir, kısmi dolum simülasyonu, komisyon + BSMV.
- [ ] `reconcile` fonksiyonu: defter ↔ broker ekstresi karşılaştırması.
- [ ] Basit web iskeleti: enstrüman listesi, bar grafiği, veri kalitesi ekranı.
- [ ] CI: `fmt`, `clippy -D warnings`, `test`, `sqlx prepare` doğrulaması.

### Çıkış kriteri
- 3 yıllık BIST verisi eksiksiz yüklendi; veri kalite raporu **bilinen ve açıklanmış** istisnalar dışında temiz.
- Rastgele 50 işlemden oluşan sentetik senaryoda defter ↔ broker farkı **0**.
- Aynı ingest iki kez çalıştırıldığında satır sayısı değişmiyor.

---

## Faz 2 — Backtest motoru ve ilk stratejiler (3 hafta)

Amaç: "güzel görünen" değil, **gerçeğe yakın** bir simülasyon.

### Görevler
- [ ] `backtest` motoru: bar-sonrası karar (no look-ahead), emir bir sonraki barın açılışında veya limit fiyattan.
- [ ] Gerçekçilik: komisyon, BSMV, **kayma (slippage)**, likidite kısıtı (bar hacminin %X'inden fazlasını alma), tavan/taban kilidi (alınamayan/satılamayan gün).
- [ ] Kısmi dolum, emir iptali, seans sonu emir geçersizliği.
- [ ] Metrikler: toplam getiri, CAGR, max drawdown, Sharpe, Sortino, Calmar, win rate, ortalama kazanç/kayıp, işlem sayısı, maruziyet, turnover.
- [ ] **Kıyas**: aynı dönemde XU100 (ve gerekirse XU030) getirisi. Alpha yoksa strateji yoktur.
- [ ] Walk-forward / out-of-sample bölme: parametre seçimi sadece in-sample'da.
- [ ] Overfit uyarısı: parametre sayısı / işlem sayısı oranı, komşu parametrelerde kararlılık testi.
- [ ] Strateji 1 ve 2'yi yaz (aşağıdaki örneklerden).
- [ ] HTML/PDF backtest raporu.

### Önerilen başlangıç stratejileri (basit ve açıklanabilir)
1. **Trend takibi**: 50/200 günlük hareketli ortalama + ATR tabanlı stop.
2. **Kırılma (breakout)**: 20 günlük yüksek + hacim onayı + piyasa rejimi filtresi (XU100 > 200MA).

İkisi de "videodan çıkarılmış" olmak zorunda değil; **motoru doğrulamak** için referans stratejilerdir. Video stratejileri Faz 4'te gelir.

### Çıkış kriteri
- Aynı backtest iki kez çalıştırıldığında **bit düzeyinde aynı** sonuç.
- Referans stratejilerin sonuçları, maliyetler açıldığında makul ölçüde düşüyor (maliyetsiz sonuç "gerçek" kabul edilmiyor).
- En az bir strateji, out-of-sample dönemde XU100'ü **maliyet sonrası** geçiyor. Geçmiyorsa: bu normaldir, devam et — ama canlıya alınmaz.

---

## Faz 3 — Paper trading ve onay akışı (3 hafta)

Amaç: uçtan uca, gerçek zamanlı, insan onaylı akış.

### Görevler
- [ ] `orchestrator`: zamanlanmış job'lar, seans takvimi, yeniden deneme, kilit (aynı job iki kez çalışmaz).
- [ ] `risk` motoru: 12 kural (bkz. `03-risk-guvenlik.md`), her biri bağımsız test edilebilir.
- [ ] `OrderProposal` üretimi: miktar, limit fiyat bandı, stop, hedef, geçerlilik süresi, gerekçe.
- [ ] Onay API'si + arayüz: plan kartı, "onayla / reddet / düzenle", toplu onay **yok** (her emir ayrı).
- [ ] Onay bildirimi: Telegram/e-posta + web.
- [ ] Zaman aşımı: onaylanmayan plan seans sonunda `EXPIRED`.
- [ ] Paper broker ile gerçek fiyatlardan yürütme, kısmi dolum, gün sonu mutabakat.
- [ ] Kill switch: arayüzden ve CLI'dan tek komutla tüm yeni emirler durur.
- [ ] Denetim kaydı ekranı: her plan için tam zincir.

### Çıkış kriteri
- 4 hafta kesintisiz paper trading (Faz 4 ile paralel yürüyebilir).
- En az 20 onaylanmış paper işlem; her birinde defter ↔ broker farkı 0.
- Kasıtlı hata senaryoları (veri gecikmesi, broker timeout, çift tıklama) sistemde çift emir veya hayalet pozisyon üretmiyor.

---

## Faz 4 — Video → strateji çıkarımı (2 hafta)

Amaç: izlediğin içerikten **denetlenebilir** strateji üretmek.

### Görevler
- [ ] Transkript edinme: resmî altyazı / YouTube Data API / elle yapıştırma. (İndirme yöntemi kullanacaksan kota ve şartları kontrol et.)
- [ ] `StrategySpec` YAML şemasını dondur (bkz. `05-strateji-ve-llm.md`).
- [ ] LLM çıkarım prompt'u: **sadece metinde açıkça söyleneni** al, uydurma; eksik alanı `null` + `open_questions` olarak işaretle.
- [ ] Şema doğrulama + "desteklenmeyen kural" tespiti (örn. "haber akışına göre" → motor desteklemiyor → reddet).
- [ ] İnsan inceleme ekranı: her kuralın yanında transkriptteki **zaman damgası ve alıntı**.
- [ ] Onaylanan spec → Rust strateji iskeleti üret (kod üretimi **taslak**; insan gözden geçirir).
- [ ] Spec'ten bağımsız **yeniden uygulama testi**: iki farklı kişi/yeniden üretim aynı sinyalleri vermeli.
- [ ] Kaynak dürüstlüğü: kanalın geçmiş performans iddialarını **doğrulamadan** kabul etme; `source_ref` ve `claim_verified: false` alanı.

### Çıkış kriteri
- Bir videodan çıkarılan spec, en az 3 yıllık veride backtest edildi ve sonuçları raporlandı.
- Spec'teki her kural, transkriptte bir alıntıya bağlı. Bağlanamayan kural spec'e giremiyor.
- LLM'in ürettiği hiçbir sayı (stop %, periyot) doğrulanmadan koda geçmiyor.

---

## Faz 5 — Gerçek emir adapter'ı (2-4 hafta)

Amaç: ilk gerçek para. **Küçük.** Gerçekten küçük.

### Ön koşullar
- [ ] Faz 2-4 çıkış kriterleri sağlandı.
- [ ] En az 8 hafta paper trading, mutabakat hatası 0.
- [ ] Broker/veri lisansı ve API erişimi netleşti.

### Görevler
- [ ] `broker::Broker` trait'i: `submit`, `cancel`, `status`, `positions`, `statement`.
- [ ] **Manual adapter** (ilk adım): emir fişi üretir (sembol, lot, fiyat, süre), sen aracı kurum uygulamasından girersin, sonucu sisteme işlersin. API yoksa bu **nihai** çözümdür ve gayet iyidir.
- [ ] Varsa gerçek API adapter'ı: kimlik bilgileri OS keyring'de, IP kısıtı, ayrı API kullanıcısı.
- [ ] Emir öncesi son kontrol: fiyat tazeliği (< N saniye), seans açık mı, limit hâlâ geçerli mi.
- [ ] `live` modu: tek işlem üst limiti = Faz 0'da belirlenenin **1/4'ü** ile başla.
- [ ] Günlük otomatik rapor: işlemler, PnL, limit kullanımı, mutabakat.
- [ ] Haftalık "backtest vs gerçek" sapma raporu.

### Çıkış kriteri
- 20 gerçek işlem, sıfır mutabakat farkı, sıfır çift emir, sıfır "bilinmeyen durum".
- Gerçekleşen kayma (slippage), backtest varsayımının **2 katından** az.
- Limit artışı ancak bu kriterler 4 hafta üst üste sağlanırsa.

---

## Faz 6 — Sertleştirme ve uzun vadeli güven (4 hafta+)

- [ ] Gözlemlenebilirlik: `tracing`, metrikler (Prometheus), alarmlar (job başarısız, veri gecikti, mutabakat farkı, limit ihlali).
- [ ] Yedekleme + geri yükleme tatbikatı (DB, config, audit log).
- [ ] Felaket senaryoları: broker çöktü, internet gitti, elektrik kesildi, saat kaydı.
- [ ] Strateji emeklilik politikası: performansı bozulan strateji otomatik olarak **küçültülür/durdurulur** (insan onayıyla).
- [ ] Yıllık vergi/maliyet raporu dışa aktarımı.
- [ ] Kod ve doküman bakımı: her karar ADR'ye.

---

## Faz 7 — Otonomi artışı (opsiyonel, 6+ ay sonra)

Sadece şu sağlandıysa:
- 6 ay kesintisiz çalışma, sıfır kritik olay.
- Kanıtlanmış, out-of-sample dayanıklı strateji.
- Mutabakat ve limit altyapısı kusursuz.

Adımlar: (1) plan onayı + otomatik emir, (2) sadece "küçük" işlemlerde tam otomatik, (3) limitli tam otonomi. Her adımda limit artışı kademeli ve geri alınabilir.

---

## İlk 10 gün — somut liste

| Gün | İş | Bitti sayılma ölçütü |
|-----|----|----------------------|
| 1 | Faz 0 kapsam dokümanı | Limitler sayı olarak yazılı |
| 2 | `cargo workspace` + crate iskeletleri | `cargo test` yeşil, boş ama derleniyor |
| 3 | `Money`, `Quantity`, `Symbol`, tick size | 10+ birim test |
| 4 | PostgreSQL + docker-compose + migrasyon | `sqlx migrate run` temiz |
| 5 | İlk veri kaynağı adapter'ı | Tek sembol, 1 yıl bar çekildi |
| 6 | İkinci veri kaynağı + karşılaştırma | İki kaynak farkı raporlandı |
| 7 | Veri kalite kontrolleri | Kasıtlı bozuk veri yakalanıyor |
| 8 | Kurumsal aksiyonlar + düzeltme | Bedelsiz senaryosu testi geçiyor |
| 9 | Paper broker + defter | Sentetik 50 işlem, fark 0 |
| 10 | Basit web: bar grafiği + veri kalite ekranı | Tarayıcıda görünüyor |

---

## Riskler ve gerçekçi beklentiler

| Risk | Etki | Önlem |
|------|------|-------|
| BIST bireysel emir API'si yok | Otomasyon sınırlı | Manual adapter'ı birinci sınıf çözüm say; mimariyi buna göre kur |
| Veri kalitesi / düzeltme hataları | Yanlış backtest | Çoklu kaynak, kurumsal aksiyon testleri, ham veri saklama |
| Overfitting | Canlıda çöküş | Walk-forward, out-of-sample, parametre sadeliği |
| LLM halüsinasyonu | Uydurma kural | Şema + alıntı zorunluluğu + insan onayı |
| Kapsam kayması | Proje bitmez | Faz çıkış kriterleri; özellik eklemek için faz atlanmaz |
| Aşırı güven | Para kaybı | Kademeli limit, paper süresi, kill switch |
| Tek kişi bakım yükü | Sistem çürür | Az bağımlılık, tek binary, otomatik test, sade mimari |

**En büyük risk teknik değil:** "backtest'te iyiydi" hissi. Bu yüzden Faz 2 ve 3'e planlanandan uzun zaman ayır.
