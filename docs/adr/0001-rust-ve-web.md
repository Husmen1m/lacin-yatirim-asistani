# ADR 0001 — Backend Rust, arayüz web

**Durum:** Kabul
**Tarih:** 2026-11-13

## Bağlam
Kişisel kullanım için, para ile temas eden, uzun süre bakımı yapılacak bir sistem. Hataların sessizce yanlış sonuç üretmemesi kritik.

## Karar
Backend Rust (axum + sqlx + tokio), arayüz ayrı bir web uygulaması (SvelteKit veya Leptos).

## Gerekçe
- Tip sistemi ve `Result` tabanlı hata yönetimi, para/zaman hatalarını derleme zamanında yakalar.
- Tek binary dağıtım, düşük bellek, uzun süreli çalışma.
- `rust_decimal` ile kayan nokta hataları ortadan kalkar.
- Arayüzün ayrı olması, API'nin tek sözleşme olmasını sağlar; arayüz değişse de çekirdek bozulmaz.

## Sonuçlar
- Veri bilimi/araştırma ekosistemi Python kadar zengin değil → araştırma için ayrı `research/` (canlı yolda değil).
- Geliştirme hızı başlangıçta daha yavaş; uzun vadede bakım maliyeti düşük.
