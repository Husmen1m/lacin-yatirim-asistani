#!/usr/bin/env bun
/**
 * Real Local Dexter Research Runner for Laçin Yol A Web Kokpit.
 * Loads Dexter's authentic SOUL.md and executes Dexter's real read-only research tools
 * (web_search) plus dexter-proxy / Gemini (gemini-3-flash-preview with thinkingBudget: 4096).
 */
import { pathToFileURL } from 'node:url';
import path from 'node:path';
import fs from 'node:fs';

const dexterDir = process.env.DEXTER_DIR || '';
const symbol = (process.env.COUNCIL_SYMBOL || '').trim().toUpperCase();
const market = (process.env.COUNCIL_MARKET || 'AUTO').trim().toUpperCase();
const userQuestion = (process.env.COUNCIL_QUESTION || '').trim();
const groundTruthSummary = (process.env.COUNCIL_BRIEFING || '').trim();
const requestedModel = (process.env.DEXTER_DEEP_MODEL || 'auto').trim();
const proxyUrl = (process.env.DEXTER_PROXY_URL || 'http://127.0.0.1:8799/v1').replace(/\/+$/, '');
const proxyModel = (process.env.OPENAI_MODEL || 'deepseek-v4.1-flash-free').trim();
const geminiKey = (process.env.GEMINI_API_KEY || process.env.GOOGLE_API_KEY || '').trim();

function emit(payload) {
  process.stdout.write(`__DEXTER_JSON__${JSON.stringify(payload)}__END_DEXTER_JSON__\n`);
  process.exit(0);
}

function tryParseStructured(text) {
  const trimmed = String(text || '').trim();
  const tryLoad = (s) => {
    try {
      const obj = JSON.parse(s);
      if (obj && typeof obj === 'object' && typeof obj.current_state_summary === 'string') {
        return obj;
      }
    } catch (_) {}
    return null;
  };
  const direct = tryLoad(trimmed);
  if (direct) return direct;
  const start = trimmed.indexOf('{');
  const end = trimmed.lastIndexOf('}');
  if (start !== -1 && end > start) {
    return tryLoad(trimmed.slice(start, end + 1));
  }
  return null;
}

function loadDexterSoul() {
  const candidates = [
    path.resolve(dexterDir, '..', 'dexter', 'SOUL.md'),
    path.join(dexterDir, 'SOUL.md'),
  ];
  for (const p of candidates) {
    if (p && fs.existsSync(p)) {
      try {
        const content = fs.readFileSync(p, 'utf8');
        if (!/laçin|lacin/i.test(content)) {
          return content;
        }
      } catch (_) {}
    }
  }
  return 'You are Dexter, an independent deep fundamental financial research agent grounded in Warren Buffett and Charlie Munger principles (economic moat, balance sheet strength, free cash flow, intrinsic value, margin of safety, and risk inversion). Always identify yourself strictly as Dexter.';
}

async function runDexterWebSearch(query) {
  const ddgPath = path.join(dexterDir, 'src', 'tools', 'search', 'duckduckgo.ts');
  if (!dexterDir || !fs.existsSync(ddgPath)) {
    return null;
  }
  try {
    const mod = await import(pathToFileURL(ddgPath).href);
    const tool = mod.duckDuckGoSearch;
    if (tool && typeof tool.invoke === 'function') {
      const raw = await Promise.race([
        tool.invoke({ query }),
        new Promise((_, rej) => setTimeout(() => rej(new Error('web_search timeout')), 8000)),
      ]);
      return typeof raw === 'string' ? raw : JSON.stringify(raw);
    }
  } catch (err) {
    console.error('[dexter] duckDuckGoSearch warning:', err?.message || err);
  }
  return null;
}

async function callProxyOrGemini(systemPrompt, userPrompt) {
  // 1) Try local dexter-proxy if running (fast 4s connect/response check)
  try {
    const resp = await fetch(`${proxyUrl}/chat/completions`, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        Authorization: 'Bearer local',
      },
      body: JSON.stringify({
        model: requestedModel === 'dexter-proxy' ? proxyModel : proxyModel,
        temperature: 0.2,
        messages: [
          { role: 'system', content: systemPrompt },
          { role: 'user', content: userPrompt },
        ],
      }),
      signal: AbortSignal.timeout(12000),
    });
    if (resp.ok) {
      const data = await resp.json();
      const txt = data?.choices?.[0]?.message?.content;
      if (txt && txt.trim()) {
        return { provider: `Gerçek Dexter · dexter-proxy (${proxyModel})`, text: txt, grounding: [] };
      }
    }
  } catch (_) {}

  // 2) Call Gemini API with deep thinkingConfig (Pro tried first when explicitly requested, then fast deep-thinking cascade)
  if (!geminiKey) {
    throw new Error('Ne dexter-proxy açık ne de GEMINI_API_KEY tanımlı.');
  }

  const baseList =
    requestedModel === 'pro'
      ? ['gemini-3.1-pro-preview', 'gemini-3-flash-preview', 'gemini-3.1-flash-lite-preview']
      : requestedModel !== 'auto' && requestedModel !== 'dexter-proxy'
        ? [requestedModel, 'gemini-3-flash-preview', 'gemini-3.1-flash-lite-preview']
        : ['gemini-3-flash-preview', 'gemini-3.1-flash-lite-preview'];

  const models = baseList.filter((m, i, arr) => m && arr.indexOf(m) === i);

  let lastErr = 'Gemini API yanıt vermedi';
  for (const m of models) {
    try {
      const url = `https://generativelanguage.googleapis.com/v1beta/models/${m}:generateContent`;
      const body = {
        system_instruction: { parts: [{ text: systemPrompt }] },
        contents: [{ role: 'user', parts: [{ text: userPrompt }] }],
        generationConfig: {
          temperature: 0.2,
          responseMimeType: 'application/json',
          thinkingConfig: { thinkingBudget: 4096 },
        },
      };
      const resp = await fetch(url, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          'x-goog-api-key': geminiKey,
        },
        body: JSON.stringify(body),
        signal: AbortSignal.timeout(30000),
      });
      if (!resp.ok) {
        lastErr = `${m} HTTP ${resp.status}`;
        continue;
      }
      const data = await resp.json();
      const cand = data?.candidates?.[0];
      const parts = cand?.content?.parts || [];
      const txt = parts
        .filter((p) => !p.thought && typeof p.text === 'string')
        .map((p) => p.text)
        .join('\n')
        .trim();
      if (txt) {
        return {
          provider: `Gerçek Dexter (${m} · Derin Düşünme)`,
          text: txt,
          grounding: [],
        };
      }
    } catch (err) {
      lastErr = `${m}: ${err?.message || err}`;
    }
  }
  throw new Error(lastErr);
}

async function main() {
  const started = Date.now();
  if (!symbol) {
    emit({ ok: false, error: 'Sembol belirtilmedi.', elapsed_ms: 0, tools_used: [], report_markdown: '', structured: null });
  }

  const toolsUsed = [];
  const soul = loadDexterSoul();
  if (soul.includes('Buffett')) {
    toolsUsed.push('dexter_soul_md');
  }

  // Execute Dexter's REAL local web_search tool for live market/earnings/news context!
  const searchQuery =
    market === 'BIST'
      ? `${symbol} hisse bilanço KAP son haberler 2026`
      : `${symbol} stock latest earnings guidance financials 2026`;

  const searchResult = await runDexterWebSearch(searchQuery);
  if (searchResult) {
    toolsUsed.push('dexter_web_search');
  }

  const systemPrompt = [
    soul,
    '',
    'GÖREVİN:',
    'Sen yukarıdaki SOUL.md ilkelerine göre çalışan gerçek Dexter finansal araştırma ajanısın.',
    'Türkçe, net, kanıta dayalı, dolambaçsız analiz yaz. Sayı uydurma; güncel Google Arama ve araç verilerinden yararlan.',
    'Kısa vadede piyasanın oylama makinesi olduğunu, uzun vadede (5+ yıl) tartı makinesi olduğunu vurgula; değer tuzağı (value trap) ile kaliteli bileşik getiri (quality compounder) ayrımını net yap; "Invert, always invert" ilkesiyle başarısızlık senaryolarını yaz.',
    'YANITINI YALNIZCA GEÇERLİ BİR JSON NESNESİ OLARAK VER (markdown kod bloğu ekleme):',
    '{',
    '  "stance_short_term": "UZAK_DUR" | "BEKLE" | "TEMKINLI_IZLE" | "FIRSAT_KADEME",',
    '  "stance_long_term": "KADEMELI_TOPLA" | "TUT" | "KADEMELI_SAT" | "BEKLE" | "UZAK_DUR",',
    '  "confidence": "YUKSEK" | "ORTA" | "DUSUK",',
    '  "current_state_summary": "3-4 cümle: güncel fiyat, bilanço kalitesi, son gelişmeler ve değerleme",',
    '  "short_term_view": "2-3 cümle: kısa vade katalizörler, makro baskı ve fiyatlama riski",',
    '  "long_term_view": "2-3 cümle: 5+ yıl güvenlik marjı, rekabet avantajı ve değer tuzağı analizi",',
    '  "key_points": ["3-5 somut temel/haber/değerleme bulgusu"],',
    '  "risks": ["2-4 inversiyon riski (neden başarısız olabilir?)"],',
    '  "full_research_memo": "Detaylı Türkçe araştırma raporu: son bilanço, büyüme, nakit akışı, değerleme, son haberler ve inversiyon özeti"',
    '}',
  ].join('\n');

  const tickerLabel = market === 'BIST' && !symbol.endsWith('.IS') ? `${symbol}.IS (Borsa İstanbul)` : symbol;
  const userPrompt = [
    `HİSSE: ${tickerLabel}`,
    userQuestion ? `KULLANICI SORUSU: ${userQuestion}` : 'KULLANICI SORUSU: Bu hissenin güncel durumu nedir? Kısa vadede ve uzun vadede alınır mı?',
    groundTruthSummary ? `KOKPİT CANLI PİYASA & BİLANÇO VERİLERİ:\n${groundTruthSummary}` : '',
    searchResult ? `DEXTER WEB_SEARCH ARAMA SONUÇLARI:\n${searchResult.slice(0, 4000)}` : '',
  ]
    .filter(Boolean)
    .join('\n\n');

  const llmRes = await callProxyOrGemini(systemPrompt, userPrompt);
  if (llmRes.grounding.length > 0) {
    toolsUsed.push('google_search_live');
  }

  const structured = tryParseStructured(llmRes.text);
  const sourcesBlock = llmRes.grounding.length
    ? `\n\nCanlı Web Kaynakları:\n${llmRes.grounding.slice(0, 5).map((g) => `- ${g.title || g.uri}: ${g.uri}`).join('\n')}`
    : '';
  const memo = (structured?.full_research_memo || llmRes.text) + sourcesBlock;

  emit({
    ok: true,
    provider: llmRes.provider,
    elapsed_ms: Date.now() - started,
    tools_used: [...new Set(toolsUsed)],
    report_markdown: memo,
    structured,
    sources: llmRes.grounding.slice(0, 6),
    error: null,
  });
}

main().catch((err) => {
  emit({
    ok: false,
    provider: 'local-dexter',
    elapsed_ms: 0,
    tools_used: [],
    report_markdown: '',
    structured: null,
    sources: [],
    error: err instanceof Error ? err.message : String(err),
  });
});
