# 05 — Video → Strateji → Kod

> Amaç: "birinin videosunda anlattığı strateji"ni, **kimin ne zaman neyi söylediği kanıtlanabilir** bir spesifikasyona ve oradan da test edilebilir koda dönüştürmek.

---

## 1. Boru hattı

```mermaid
flowchart LR
    V[Video / Not] --> T[Transkript]
    T --> X[LLM: yapı çıkarımı]
    X --> S{Şema + alıntı<br/>doğrulaması}
    S -- red --> X
    S -- geçti --> H[İnsan incelemesi]
    H -- red --> X
    H -- onay --> P[StrategySpec v1]
    P --> I[Rust implementasyonu<br/>insan yazar]
    I --> B[Backtest]
    B --> D{Karar}
    D -- geçti --> L[Paper]
    D -- kaldı --> P
```

**Kritik:** ok, LLM'den doğrudan koda gitmiyor. Arada iki kapı var: şema ve insan.

---

## 2. Transkript edinme

Sırayla tercih:
1. **Elle yapıştırma / kendi notların** — en güvenli, en az hukuki risk, en yüksek kalite.
2. **Resmî altyazı** (varsa) veya YouTube Data API üzerinden erişilebilen metin.
3. Üçüncü taraf araçlar — platform şartları ve telif açısından riskli; kişisel arşiv dışında kullanma, yeniden yayınlama.

Saklama: `data/sources/<channel>/<video_id>.json` — başlık, url, yayın tarihi, süre, transkript, dil, elde etme yöntemi, hash.

---

## 3. `StrategySpec` şeması

Amaç: **makinenin uygulayabileceği kadar dar**, insanın okuyabileceği kadar açık.

```yaml
schema_version: 1
id: "kanal-x-trend-kirilimi"
name: "20 Günlük Kırılma + Hacim Onayı"
source:
  channel: "Kanal X"
  video_id: "abc123"
  video_title: "..."
  published_at: 2025-03-14
  url: "https://..."
  transcript_hash: "sha256:..."
  extraction_method: "official_captions"
  extraction_model: "model-adı"
  extracted_at: 2026-11-13
  human_reviewed_by: "lacin"
  claim_verified: false          # kanalın performans iddiası bağımsız doğrulandı mı

universe:
  market: BIST
  filter:
    min_daily_turnover_try: 50_000_000
    exclude_sectors: []
    min_price_try: 5

timeframe: 1d
direction: long_only

entry:
  all_of:
    - rule: close_above_rolling_max
      params: { lookback: 20 }
    - rule: volume_above_avg
      params: { lookback: 20, multiplier: 1.5 }
  market_filter:
    - rule: index_above_ma
      params: { index: XU100, period: 200 }

exit:
  any_of:
    - rule: close_below_rolling_min
      params: { lookback: 10 }
  stop: { type: atr_multiple, atr_period: 14, multiple: 2.0 }
  take_profit: null
  time_stop_bars: null

sizing:
  method: risk_per_trade          # risk motoru uygular
  risk_per_trade_pct: 0.5

constraints:
  max_positions: 8
  max_position_pct: 15
  no_reentry_same_day: true

claims:                            # videoda iddia edilenler — DOĞRULANMAMIŞ
  - text: "Bu strateji ayda ortalama %8 getiriyor"
    timestamp: "12:34"
    verified: false

rules:                             # her kural alıntıya bağlı
  - id: r1
    text: "Fiyat 20 günün en yükseğini geçerse al"
    quote: "...20 günlük zirvesini hacimle birlikte kırarsa..."
    timestamp: "04:12"
  - id: r2
    text: "Hacim 20 günlük ortalamanın 1.5 katı olmalı"
    quote: "...hacmin en az bir buçuk katı olması lazım..."
    timestamp: "05:03"

open_questions:
  - "Stop seviyesi videoda net söylenmiyor; ATR 2x varsayıldı."
confidence: 0.72
```

### Şema kuralları
- `rules` içindeki her kural **zorunlu** `quote` + `timestamp` taşır. Yoksa spec geçersiz.
- Desteklenmeyen kural tipleri reddedilir: "haber akışı", "sosyal medya duyarlılığı", "grafik üzerinde elle çizilen trend" gibi makineyle nesnelleştirilemeyen şeyler → `open_questions`'a düşer, kodlanmaz.
- `claims` bölümü **asla** strateji mantığına girmez. Sadece kayıt.
- `confidence` < 0.6 ise spec otomatik olarak "insan tam yeniden yazmalı" kuyruğuna düşer.

---

## 4. LLM çıkarım prompt'u — ilkeler

1. **Sadece metinde olan.** "Muhtemelen", "genelde" gibi ifadeleri kurala çevirme; `open_questions`.
2. **Sayı uydurma.** Videoda "belirli bir periyot" deniyorsa `null` bırak.
3. **Alıntısız kural yok.** Her kural için birebir alıntı + zaman damgası.
4. **Reklam/uyarı/vaat ayıklama.** "Garantili", "kesin" gibi ifadeler `claims`'e gider, `rules`'a değil.
5. **Dil:** Türkçe transkript → Türkçe açıklama, İngilizce alan adları (şema sabit).
6. **Çıktı:** sadece JSON, `deny_unknown_fields` ile parse.

Prompt'a **hiçbir zaman** portföy, pozisyon, emir veya kimlik bilgisi konmaz.

### İki aşamalı çıkarım (önerilen)
- **Aşama 1 — envanter:** videodaki tüm iddiaları ve kural adaylarını çıkar (geniş).
- **Aşama 2 — nesnelleştirme:** her adayı desteklenen kural sözlüğüne eşle; eşleşmeyenleri `open_questions`'a at.

Bu, tek seferlik çıkarımdan belirgin şekilde daha az halüsinasyon üretir.

---

## 5. Desteklenen kural sözlüğü (başlangıç)

| Kategori | Kural tipleri |
|----------|---------------|
| Trend | `close_above_ma`, `ma_cross`, `index_above_ma`, `higher_highs` |
| Momentum | `rsi_below`, `rsi_above`, `roc_above` |
| Kırılma | `close_above_rolling_max`, `close_below_rolling_min` |
| Hacim | `volume_above_avg`, `turnover_above` |
| Volatilite | `atr_above`, `bb_width_below` |
| Risk | `stop_atr`, `stop_pct`, `take_profit_pct`, `time_stop` |
| Portföy | `max_positions`, `sector_cap`, `no_reentry_same_day` |

Sözlükte olmayan bir kural gerekiyorsa: **önce sözlüğü genişlet** (yeni kural + testleri), sonra spec'i kabul et. Spec'i koda özel hack ile uygulama.

---

## 6. Spec → Rust implementasyonu

- Spec'ten **iskelet** üretilebilir (struct, parametreler, TODO'lar).
- `on_bar` gövdesini **insan yazar veya satır satır onaylar**. Otomatik üretilen karar mantığı canlıya çıkmaz.
- Her strateji için **golden test**: sabit veri + sabit parametre → beklenen sinyal listesi. Spec değişince test güncellenir, sessiz değişim olmaz.
- `code_hash` + `spec_hash` birlikte `strategy_versions`'a yazılır. Geriye dönük "bu sinyal hangi spec'ten çıktı?" cevaplanabilir.

---

## 7. "Tarafsız ve güvenilir kaynak" nasıl doğrulanır?

Bunu bir kez, yazılı olarak yap:

| Kontrol | Soru |
|---------|------|
| Kanıt | Söylediği strateji için **işlem geçmişi/ekstre** paylaşıyor mu, yoksa anlatı mı? |
| Seçim yanlılığı | Sadece kazandığı işlemleri mi gösteriyor? |
| Zaman ufku | Strateji hangi piyasada, hangi dönemde test edilmiş? Türkiye'ye uyarlanabilir mi? |
| Maliyet | Komisyon, kayma, vergi konuşuyor mu? |
| Değişmezlik | Kurallar videodan videoya tutarlı mı, yoksa her seferinde "duruma göre" mi? |
| Çıkar çatışması | Sponsorluk, kurs satışı, aracı kurum ilişkisi var mı? |
| Doğrulanabilirlik | Söylediği kural, veriyle **tekrar üretilebilir** mi? |

Sonuç: `sources` tablosunda `trust_level` (A/B/C) ve gerekçe. Bu seviye **pozisyon boyutunu değil**, sadece stratejinin hangi öncelikle test edileceğini etkiler.

---

## 8. Yaygın tuzaklar

1. Videoda anlatılan "sistem"in **giriş** kuralları net, **çıkış** kuralları belirsiz olur. Belirsizliği varsayımla doldurup sonucu "videonun stratejisi" diye sunma; `open_questions`'da tut.
2. Video 2021 boğa piyasasında çekilmiştir; 2022-2024'te çalışmayabilir. Rejim analizi zorunlu.
3. "Ayda %8" gibi iddialar bileşik olarak yılda %150 demektir. Bu iddia **doğrulanana kadar yok** sayılır.
4. Aynı stratejiyi farklı parametrelerle 50 kez test edip en iyisini seçmek = overfitting. Deneme sayısını kaydet, çoklu test düzeltmesi uygula.
5. Videodaki grafikler **düzeltilmemiş** fiyat olabilir; senin verin düzeltilmişse sinyaller farklı çıkar. Hangisini kullandığını yaz.
