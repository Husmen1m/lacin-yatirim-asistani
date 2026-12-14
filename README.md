# Laçin Yatırım Asistanı — Tek Binary Kişisel Yatırım Karar Destek Kokpiti

> **Uyarı & Bağımsızlık Feragatnamesi:**
> - Bu yazılım **Laçin Arıkan ile bağlantılı resmi bir ürün değildir**; halka açık eğitim içeriklerinden esinlenilerek hazırlanmış bağımsız, kişisel bir araçtır.
> - Yalnızca kişisel eğitim, kayıt tutma ve kural tabanlı karar desteği içindir; **yatırım tavsiyesi değildir** ve **otomatik aracı kurum emri göndermez**.
> - **Canlı Veri Kaynakları:** Fiyat, bilanço ve haber verileri Yahoo Finance ve Google News RSS'nin kamuya açık uçlarından yalnızca kişisel/eğitim amaçlı yerel kullanım için çekilir; ticari veri yeniden dağıtımı için kullanılmaz.
> - **Harici Dexter Entegrasyonu:** Opsiyonel yerel ajan entegrasyonu (`DEXTER_DIR`) kullanıcının kendi bilgisayarındaki harici bir kurulumdur; bu depo Dexter kaynak kodunu içermez.

**Deterministik Rust çekirdekli** (`10` crate), gömülü `SQLite WAL` + `FTS5` yerel arama motorlu, canlı piyasa veri akışlı (`Yahoo Finance` + `Google News RSS`), çift analist konseyine (**Laçin + Dexter**) sahip, tek binary (`axum` + `rust-embed` Web SPA) portföy karar destek kokpitidir.

📖 **Detaylı Son Kullanıcı Rehberi:** [Nasıl Kullanılır? (`docs/KULLANMA-KILAVUZU.md`)](docs/KULLANMA-KILAVUZU.md)

---

## Proje Durumu

- [x] **Aşama 1 — Master Playbook & Kanıtlı Kural Envanteri:** 12 bölümlük Playbook (`docs/playbook/00..11`) ve **26 kural / 67 birebir alıntı** içeren `rules/lacin-rules-v1.yaml`
- [x] **Aşama 2 — Mimari Sadeleştirme & API Sözleşmesi:** `docs/00-kapsam.md`, `docs/adr/0004-portfoy-ve-dongu-odakli-mimari.md`, `docs/api-contract.md`, `config/lacin.example.toml` & `config/demo.toml`
- [x] **Aşama 3A — Deterministik Rust Çekirdeği & Simülatör:** `domain`, `rules`, `ledger`, `engine`, `simulator` (`#![forbid(unsafe_code)]`, sıfır `f64`, sıfır `unwrap()`/`expect()`)
- [x] **Aşama 3B & 4 — Tek Binary Web Kokpit, Canlı Veri & Asistan Konseyi:** `store` (SQLite WAL), `data` (BIST/ABD/Emtia canlı adapter), `rag` (SQLite FTS5), `api` (`axum` REST + Laçin/Dexter Konseyi), `app` (gömülü `web/` SPA)

---

## Değişmez Mühendislik İlkeleri

1. **Otomatik Emir Yoktur ([ADR 0002](docs/adr/0002-llm-karar-vermez.md)):** Lot boyutları, kademeler ve risk eşikleri deterministik Rust motorundadır; her işlem manuel onay ve psikoloji kontrol listesi gerektirir.
2. **Sıfır `f64` / Sıfır `unsafe` / Sıfır `unwrap`:** Parasal ve oransal hesapların tamamında `rust_decimal::Decimal`; çekirdekte I/O'suz saf tasarım.
3. **Tek Doğru Kaynak Defter & Hash Zincirli Denetim:** `cash_ledger` + `fills` tek doğru kaynaktır (`positions` türetilir); her karar ve işlem SHA-256 hash zincirli `audit_log`'a kaydedilir.

---

## Ön Koşullar ve Hızlı Başlangıç (Temiz Klon)

### Gereksinimler
- **Rust** `1.78+` (`cargo`, Windows'ta MSVC Build Tools)
- **Node.js** `20+` (`web/` arayüzünü derlemek için)
- *(Opsiyonel)* **Python** `3.10+` (`pip install -r requirements.txt` — doğrulama/transkript araçları için)
- *(Opsiyonel)* **Bun** + `.env` (bkz. `.env.example` — Asistan Masası'nda Gemini/Dexter çalıştırmak için)

### 1. Web Arayüzünü Derleyin
```bash
cd web
npm ci
npm run build
cd ..
```

### 2. Tek Binary Kokpiti Başlatın
**Demo verisiyle denemek için:**
```bash
cargo run -p app -- --config config/demo.toml --seed-demo
```

**Kendi temiz kişisel portföyünüzle başlamak için:**
```bash
cp config/lacin.example.toml config/kisisel.toml
cargo run -p app -- --config config/kisisel.toml --db data/kisisel.sqlite
```

Tarayıcıda **`http://127.0.0.1:3080`** adresini açın. (Çevrimdışı test için komut sonuna `--offline` ekleyebilirsiniz.)

> **Yerel RAG Notu:** Telif hakları nedeniyle ham YouTube transkriptleri (`data/sources/lacin-arikan/`) repoya dahil değildir. Kendi transkript arşivinizi `tools/transkript/sync.py` ile oluşturursanız kokpit açılışta otomatik olarak `SQLite FTS5` indeksine yükler.

---

## Dosya ve Klasör Haritası

```text
.
├── Cargo.toml                           # 10 crate'lik Rust workspace
├── crates/
│   ├── domain/                          # Money(Decimal), Currency, AssetClass, Fill, CashLedger, AuditEvent
│   ├── rules/                           # rules/lacin-rules-v1.yaml yükleyici ve doğrulayıcı
│   ├── ledger/                          # FIFO defter, %3 USD enflasyonlu reel maliyet, 300× FÖ
│   ├── engine/                          # Avcı-Toplayıcı, 4-kademe satış, 9-fon, BES, metal pariteleri, hash zinciri
│   ├── simulator/                       # Lump-Sum vs Laçin Yatırım Asistanı tarihsel backtest
│   ├── store/                           # SQLite WAL + sqlx migrasyonları + demo seed
│   ├── data/                            # Canlı Yahoo Finance / Google News RSS / BIST & ABD veri adaptörü
│   ├── rag/                             # Yerel SQLite FTS5 Türkçe transkript arama motoru
│   ├── api/                             # Axum REST API + Laçin & Dexter Asistan Konseyi
│   └── app/                             # Tek binary giriş noktası (rust-embed Web SPA + API)
├── web/                                 # Vanilla TypeScript + Vite Web Kokpit (8 ekran)
├── migrations/                          # SQLite WAL şema migrasyonları
├── rules/lacin-rules-v1.yaml            # 26 kanıtlı kural, 67 birebir alıntı
├── docs/                                # Kılavuz, API sözleşmesi, ADR'ler ve Master Playbook
└── tools/                               # transkript, playbook, council ve doğrulama araçları
```

---

## Doğrulama Komutları

```bash
# 1. Web arayüzü derlemesi
cd web && npm ci && npm run build && cd ..

# 2. Rust biçimlendirme, lint ve tüm workspace testleri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace

# 3. Statik denetim ve bağımsız Python finansal matematik çapraz doğrulaması
python tools/verify/static_audit.py
python tools/verify/cross_verify_math.py
```
