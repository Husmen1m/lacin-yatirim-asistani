# Laçin Arıkan — Kişisel Yatırım Karar Destek Sistemi (Yol A)

> **Uyarı:** Bu yazılım kişisel eğitim, kayıt tutma ve kural tabanlı karar desteği içindir; yatırım tavsiyesi değildir ve **otomatik aracı kurum emri göndermez**. Her işlem kullanıcının manuel onayıyla gerçekleşir.

`@LaçinArıkan` YouTube kanalının **481 / 481** halka açık videosunun (**86,80 saat**, `2025-12-25` → `2026-12-01`) eksiksiz transkripsiyonu ve kanıtlı kural çıkarımı üzerine inşa edilmiş, **deterministik Rust çekirdekli**, dolar bazlı (yıllık `%3` USD enflasyon düzeltmeli), çoklu varlıklı (BIST, Fon Sepeti, BES, Altın/Gümüş/Platin, Eurobond, Yedek Akçe) yatırım asistanıdır.

---

## Proje Durumu (Yol A — Yeni Plan)

- [x] **Veri Toplama & Doğrulama:** 481 / 481 video transkripti (%100, 86,80 saat, 59 ekran notlu eğitim, 267 terimlik sözlük)
- [x] **Aşama 1 — Master Playbook & Kanıtlı Kural Envanteri:** 13 kronolojik kanıt dosyası (`data/playbook/dossiers/`), 12 bölümlük Playbook (`docs/playbook/00..11`), **26 kural / 67 birebir doğrulanmış alıntı** içeren `rules/lacin-rules-v1.yaml` ve şeffaf `11-sadelestirme-ve-evrim-defteri.md`
- [x] **Aşama 2 — Kapsam, Mimari Sadeleştirme & API Sözleşmesi:** Revize `docs/00-kapsam.md`, `docs/adr/0004-portfoy-ve-dongu-odakli-mimari.md`, `docs/api-contract.md`, `config/lacin.example.toml` & `config/demo.toml`
- [x] **Aşama 3A & 4 — Deterministik Rust Çekirdeği & Dolar Bazlı Simülatör:** `domain`, `rules`, `ledger`, `engine`, `simulator` Cargo workspace'i (`unsafe_code = "forbid"`, sıfır `f64` para, sıfır `unwrap()`/`expect()`, Python kuruş çapraz doğrulaması)
- [ ] **Aşama 3B — Tek-Binary API (`axum` + gömülü `SQLite`) ve Web Arayüzü** *(sonraki adım)*

---

## Değişmez Mühendislik İlkeleri

1. **LLM Karar Verici Değildir ([ADR 0002](docs/adr/0002-llm-karar-vermez.md)):** Al/sat önerisi, lot boyutu ve risk kuralları %100 deterministik Rust motorundadır.
2. **Sıfır Gizli Sadeleştirme:** `rules/lacin-rules-v1.yaml` içindeki her kural birebir transkript kanıtı (`video_id`, `published_at`, `[MM:SS]`, `verbatim_quote`) ve zorunlu `sadelestirme_notu` taşır.
3. **Sıfır `f64` / Sıfır `unsafe` / Sıfır `unwrap`:** Parasal ve oransal hesapların tamamında `rust_decimal::Decimal`; tüm çekirdekte `#![forbid(unsafe_code)]`; `thiserror` ile tip güvenli hata yönetimi; I/O'suz saf çekirdek.
4. **Tek Doğru Kaynak Defter & Hash Zincirli Denetim:** `cash_ledger` + `fills` tek doğru kaynaktır (`positions` türetilir); her karar ve işlem SHA-256 hash zincirli `audit_log`'a kaydedilir.

---

## Dosya ve Klasör Haritası

```text
.
├── Cargo.toml                           # Rust workspace (domain, rules, ledger, engine, simulator)
├── config/
│   ├── lacin.example.toml               # Kişisel yapılandırma şablonu ([KULLANICI_DOLDURACAK])
│   └── demo.toml                        # Uçtan uca test için sentetik Laçin demo profili
├── crates/
│   ├── domain/                          # Money(Decimal), Currency, AssetClass, Fill, CashLedger, AuditEvent, MarketClock
│   ├── rules/                           # rules/lacin-rules-v1.yaml katı yükleyici ve doğrulayıcı
│   ├── ledger/                          # Tek doğru kaynak defter, %3 USD enflasyonlu reel maliyet, Net Varlık, 300x FÖ
│   ├── engine/                          # Avcı-Toplayıcı, 4-kademe satış & Sıfır Maliyet, 9-fon, BES, XAU/XAG, XPT/XAU, Eurobond, Hash Zinciri
│   └── simulator/                       # Dolar bazlı uzun vade backtest (Lump-Sum vs Avcı-Toplayıcı + Sıfır Maliyet + XAU/XAG)
├── rules/
│   └── lacin-rules-v1.yaml              # 26 kanıtlı kural, 67 birebir alıntı (tek doğru kaynak)
├── docs/
│   ├── 00-kapsam.md                     # Yol A kişisel kapsam ve [KULLANICI_DOLDURACAK] listesi
│   ├── api-contract.md                  # REST API, JSON DTO ve SQLite (PostgreSQL uyumlu) şeması
│   ├── adr/0001..0004-*.md              # Mimari karar kayıtları
│   └── playbook/00..11-*.md             # Master Playbook, 10 Sütun ve Sadeleştirme/Evrim Defteri
├── data/
│   ├── sources/lacin-arikan/            # 481 ham JSON transkript + catalog.json
│   └── playbook/                        # İndeksler ve 13 kronolojik kanıt dosyası (dossiers/)
├── kaynaklar/lacin-arikan/              # 481 okunabilir Markdown transkript + 00-liste.md
└── tools/
    ├── transkript/                      # sync.py + 267 terimlik sözlük
    ├── playbook/                        # build_index.py, extract_dossiers.py, verify_rules.py, generate_playbook_docs.py
    └── verify/                          # Bağımsız Python kuruş doğrulama & statik tarama araçları
```

---

## Hızlı Doğrulama Komutları

```powershell
# 1. Playbook kural & birebir alıntı doğrulaması
python tools/playbook/verify_rules.py

# 2. Rust biçimlendirme, lint ve tüm workspace testleri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace

# 3. Bağımsız Python finansal matematik çapraz doğrulaması
python tools/verify/cross_verify_math.py
```
