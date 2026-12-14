# Sütun 10 — Finansal Özgürlük Matematiği (300× ve %4 Kuralı)

> **Kapsam:** 481 video (86,80 saat, `2025-12-25` → `2026-12-01`) | **Doğrudan Eşleşen Kural Sayısı:** 1 | **Kanıt Kaynağı:** [`rules/lacin-rules-v1.yaml`](../../rules/lacin-rules-v1.yaml)

## Özet ve İlke Çerçevesi

Finansal özgürlük çok zengin olmak değil, **başkası için çalışmak zorunda olmamaktır**. Temel hedef formülü: **Hedef Net Yatırım Varlığı = Aylık Gider (USD) × 300** (ör. $1.500 × 300 = $450.000; $2.000 × 300 = $600.000). Bu tutarın yılda **%4'ü** çekilirken kalan anaparanın USD enflasyonu üzerinde büyütülmesi hedeflenir. İlk yıllardaki art arda kriz riskine (**sequence-of-returns**) karşı çeşitlendirme ve nakit/pasif gelir tamponu korunur.

## Kanıtlı Kurallar

### `R-10-01` — 300× Finansal Özgürlük Hedefi ve %4 Güvenli Çekim Kuralı
- **Kategori / Uygulama Tipi:** `financial_freedom` / `sizing_model` | **Durum:** `active`
- **Özet:** Finansal özgürlük, başkası için çalışmak zorunda olmamaktır. Hedef Net Yatırım Varlığı = Aylık Gider (USD) × 300 (= yıllık gider / 0,04). Portföyden yılda en fazla %4 çekilirken kalan anapara USD enflasyonunun üzerinde büyütülür.
- **Parametreler:** `monthly_expense_multiplier_default=300`, `monthly_expense_multiplier_aggressive=200`, `monthly_expense_multiplier_conservative=400`, `safe_withdrawal_rate_annual=0.04`, `sequence_of_returns_warning=True`
- **İstisnalar ve Bağlam:**
  - 200x daha riskli, 400x–500x daha güvenli alternatif çarpanlardır; Laçin '300 kat daha güvenli bir sayı' olarak 300x'i temel alır.
  - Emekliliğin ilk 2–3 yılında üst üste büyük borsa çöküşü (sequence-of-returns riski) yaşanırsa %4 çekim sonsuz değil 20–25 yıl sürebilir; bu nedenle çeşitlendirme ve nakit/pasif gelir yastığı şarttır.
- **Sadeleştirme / Normalleştirme Notu:** Kaynakta 200x, 300x, 400x ve 500x çarpanları tartışılır ve 300x (%4 kuralı) ana formül olarak kullanılır (örn. $1.500 × 300 = $450.000 veya $2.000 × 300 = $600.000). Varsayılan çarpan 300 olarak sabitlenmiş, 200 ve 400 referansları da parametrelerde saklanmıştır.
- **Birebir Transkript Kanıtları:**
  - `2025-12-26` | `30GygMoZc_w` | `[04:54]` | *FİNANSAL ÖZGÜRLÜK NEDİR? PART 1*  
    > "Daha yüksek bir rakamla da, mesela 400'le de çarpabilirsiniz. Bu şu demek: Eğer 300'le çarpıyorsanız, her yıl portföyünüzün yüzde dördünü bozdurup onunla yaşıyorsunuz."
  - `2026-08-12` | `uth6xo8dT8Q` | `[02:01]` | *BEŞİNCİ  ADIMIMIZ... REFAH ADIMI... 5 ADIM STRATEJİMİ AÇIKLIYORUM...*  
    > "Şimdi 300 kat daha güvenli bir sayı. Mesela örnek olarak söyleyeyim, aileniz 2.000 dolarla yaşayabiliyorsan, başka tarihlerde bu video izlenebilir diye özellikle dolar üzerinden yapıyorum."
  - `2026-10-04` | `sZShZGsYQlk` | `[05:32]` | *KEŞKE ZENGİN DOĞSAYDIM🙏😉🎯*  
    > "Bu yüzde dört kuralı demek. Yani portföyünüzün yüzde dördünü çekerseniz bununla sizin aslında geri kalan kısmını dolar enflasyonun üzerinde büyütmeye devam edebiliyorsanız sonsuza kadar yaşayabiliyor olmanız lazım."

## Karar Öncesi Psikoloji ve Disiplin Kontrol Soruları

1. Aylık gerçek giderimi USD cinsinden dürüstçe hesaplayıp 300× hedefimi güncelledim mi?
2. Net varlık hesabımda değer kaybeden tüketim mallarını (araba vb.) yatırım varlığından ayırdım mı?
3. Emeklilik başlangıcında art arda 2–3 kötü yıl riskine karşı nakit/pasif gelir yastığım hazır mı?

## Bu Sütundaki En Yüksek İlgili Ana Videolar (Top 10)

| Tarih | Video ID | Süre | Ekran Notu | Başlık |
| :--- | :--- | ---: | ---: | :--- |
| `2025-12-27` | `ESZWznuqPwQ` | 752s | 0 | Finansal Özgürlük Nedir? Part 2 |
| `2026-02-02` | `vyCl0uXT6wk` | 63s | 0 | finansal özgürlük sadece pasif gelirle mi elde edilir. yaygın bir hata.. |
| `2026-01-11` | `Y8Fxxtly1IU` | 803s | 0 | PASİF GELİR KAYNAKLARI NELERDİR? |
| `2025-12-26` | `30GygMoZc_w` | 665s | 0 | FİNANSAL ÖZGÜRLÜK NEDİR? PART 1 |
| `2026-03-05` | `ystMcXgQncg` | 879s | 0 | MUTLAKA İZLE: FİNANSAL ÖZGÜRLÜĞÜN FORMÜLÜNÜ VERİYORUM... |
| `2026-01-10` | `BU1rW-Zrf1Y` | 740s | 0 | PASİF GELİR NEDİR? |
| `2026-09-12` | `fqiU-nVQ8qA` | 670s | 0 | PARAM NE KADAR... AÇIKLIYORUM🤫🫣😉 |
| `2026-02-06` | `WJ6rURyeJZI` | 34s | 0 | zenginlik mi finansal özgürlük mü, kararını ver 😉😄🙏 |
| `2026-01-31` | `TlFZIBkYgrs` | 39s | 0 | finansal özgürlük bize ne katar.. gerçek özgürlük budur... 👍😉☺️ |
| `2026-11-23` | `CEdpyMhA2D4` | 827s | 1 | ANI YAŞAMAK MI😂🤔🤭 |
