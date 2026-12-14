# ADR 0003 — Emir yürütme adapter ile soyutlanır, ilk adapter manuel

**Durum:** Kabul
**Tarih:** 2026-11-13

## Bağlam
BIST'te bireysel yatırımcı için herkese açık self-servis emir API'si yok. Aracı kurumdan kuruma değişen, çoğu zaman kurumsal onay gerektiren erişimler var. Bu belirsizlik mimariyi kilitlememeli.

## Karar
`Broker` trait'i tanımlanır. Uygulamalar:
1. `PaperBroker` — geliştirme ve doğrulama.
2. `ManualBroker` — emir fişi üretir, kullanıcı kurum uygulamasından uygular, sonuç sisteme işlenir.
3. `LiveBroker` — yalnızca erişim netleştiğinde.

## Gerekçe
- Otomasyon, mimarinin ön koşulu değil; doğru muhasebe ve risk ön koşul.
- Manuel akış bile aynı defter, mutabakat, denetim ve risk altyapısını kullanır.
- Yeni bir broker eklemek, çekirdekte tek satır değişiklik gerektirmez.

## Sonuçlar
- Otomasyon beklentisi gerçekçi tutulur; "tam otomatik" bir vaat olarak sunulmaz.
- Broker API'si bulunursa geçiş maliyeti düşük.
