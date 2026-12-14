# ADR 0002 — LLM karar verici değil, çevirmen

**Durum:** Kabul
**Tarih:** 2026-11-13

## Bağlam
Stratejiler YouTube içeriğinden çıkarılacak. LLM'ler metni iyi yapıya çevirir ama deterministik değildir, halüsinasyon üretir ve prompt injection'a açıktır.

## Karar
LLM yalnızca **metin → yapı** (StrategySpec) ve **yapı → açıklama** dönüşümü yapar. Sinyal, boyut, emir üretmez. Broker erişimi yoktur. Çıktısı katı şema + alıntı zorunluluğu + insan onayından geçer.

## Gerekçe
- Aynı girdiye farklı cevap veren bir bileşen, para kararlarında test edilemez.
- Strateji kuralları denetlenebilir olmalı; "model öyle dedi" bir gerekçe değildir.
- İnsan onayı zaten akışta var; LLM'i oraya koymak riski artırır, hız kazandırmaz.

## Sonuçlar
- Strateji eklemek daha yavaş (insan implementasyonu gerekir) ama güvenli.
- LLM sağlayıcısı değişse bile sistem çalışmaya devam eder.
