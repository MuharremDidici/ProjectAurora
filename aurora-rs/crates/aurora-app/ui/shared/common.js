/* ==========================================================================
 * Project Aurora — Shared UI Runtime Helpers (window.AuroraCommon)
 * Loaded by Crown, Dock, and Widgets via https://aurora.local/shared/common.js
 * ========================================================================== */
(function (global) {
    'use strict';

    const ALL_VISUAL_STYLES = [
        'liquid-glass',
        'bento-silk',
        'linear-precision',
        'mono-matrix',
        'spatial-vision',
        'cyber-prism',
        'high-contrast'
    ];

    function escHtml(str) {
        return String(str ?? '').replace(/[&<>"']/g, function (c) {
            return {
                '&': '&amp;',
                '<': '&lt;',
                '>': '&gt;',
                '"': '&quot;',
                "'": '&#39;'
            }[c];
        });
    }

    function escJsAttr(str) {
        return String(str ?? '')
            .replace(/&/g, '&amp;')
            .replace(/\\/g, '\\\\')
            .replace(/'/g, "\\'")
            .replace(/"/g, '&quot;')
            .replace(/</g, '&lt;')
            .replace(/>/g, '&gt;')
            .replace(/\r/g, '\\r')
            .replace(/\n/g, '\\n')
            .replace(/\u2028/g, '\\u2028')
            .replace(/\u2029/g, '\\u2029');
    }

    function safeDomId(id) {
        return String(id || '').replace(/[^A-Za-z0-9_-]/g, '_');
    }

    function safeCssColor(raw) {
        const s = String(raw ?? '').trim();
        if (/^#[0-9a-f]{3,8}$/i.test(s)) return s;
        if (/^(rgb|hsl)a?\(\s*[0-9.,%\s]+\)$/i.test(s)) return s;
        return '';
    }

    function parseHexRgb(hex, fallback) {
        const fb = Array.isArray(fallback) && fallback.length === 3 ? fallback : [56, 189, 248];
        let h = String(hex || '').replace('#', '').trim();
        if (h.length === 3) {
            h = h[0] + h[0] + h[1] + h[1] + h[2] + h[2];
        } else if (h.length === 8) {
            h = h.slice(2);
        }
        if (h.length !== 6 || !/^[0-9a-fA-F]{6}$/.test(h)) return fb;
        const n = parseInt(h, 16);
        if (Number.isNaN(n)) return fb;
        return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
    }

    function hexToRgba(hex, alpha) {
        const [r, g, b] = parseHexRgb(hex, [15, 23, 42]);
        const a = Number.isFinite(Number(alpha)) ? Math.max(0, Math.min(1, Number(alpha))) : 1;
        return `rgba(${r},${g},${b},${a})`;
    }

    function relativeLuminance(hex) {
        const [r, g, b] = parseHexRgb(hex, [56, 189, 248]).map(function (v) {
            const c = v / 255;
            return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
        });
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    }

    function contrastRatio(fgHex, bgHex) {
        const l1 = relativeLuminance(fgHex);
        const l2 = relativeLuminance(bgHex);
        const hi = Math.max(l1, l2);
        const lo = Math.min(l1, l2);
        return Math.round(((hi + 0.05) / (lo + 0.05)) * 100) / 100;
    }

    function pickReadableInk(bgHex) {
        return contrastRatio('#050B16', bgHex) >= contrastRatio('#FFFFFF', bgHex)
            ? '#050B16'
            : '#FFFFFF';
    }

    function normTr(str) {
        const s = String(str ?? '');
        if (!/[^\x00-\x7F]/.test(s)) {
            return s.toLowerCase();
        }
        return s
            .replace(/[İIı]/g, 'i')
            .replace(/[Çç]/g, 'c')
            .replace(/[Ğğ]/g, 'g')
            .replace(/[Öö]/g, 'o')
            .replace(/[Şş]/g, 's')
            .replace(/[Üü]/g, 'u')
            .toLowerCase()
            .normalize('NFD')
            .replace(/[\u0300-\u036f]/g, '');
    }

    function applyThemeVars(themeObj, opts) {
        if (!themeObj || !themeObj.colors || typeof document === 'undefined') return;
        const options = opts || {};
        const t = themeObj;
        const c = t.colors;
        const isLight = t.colorMode === 'Light';
        const styleId = t.visualStyle || (isLight ? 'bento-silk' : 'liquid-glass');
        const root = document.documentElement.style;
        const body = document.body;

        if (body) {
            const stylesList = Array.isArray(options.visualStyles) ? options.visualStyles : ALL_VISUAL_STYLES;
            for (const s of stylesList) {
                body.classList.toggle('style-' + s, s === styleId);
            }
            body.classList.toggle('mode-light', isLight);
            body.classList.toggle('mode-dark', !isLight);

            const prevThemeId = body.dataset.auroraThemeId || '';
            if (prevThemeId && prevThemeId !== t.id) {
                body.classList.remove('theme-' + prevThemeId);
            }
            if (t.id) {
                body.classList.add('theme-' + t.id);
                body.dataset.auroraThemeId = t.id;
            }

            if (options.cornerRadiusPreset !== undefined) {
                const rad = String(options.cornerRadiusPreset || 'modern').toLowerCase();
                body.classList.toggle('radius-sharp', rad === 'sharp');
                body.classList.toggle('radius-modern', rad === 'modern');
                body.classList.toggle('radius-capsule', rad === 'capsule' || rad === 'soft');
                body.classList.toggle('radius-soft', rad === 'soft' || rad === 'capsule');
            }
            if (options.eco !== undefined || options.ecoModeActive !== undefined) {
                body.classList.toggle('eco-mode', Boolean(options.eco ?? options.ecoModeActive));
            }
        }

        const minOp = options.minOpacity !== undefined ? Number(options.minOpacity) : 0.55;
        const rawOp = typeof t.surfaceOpacity === 'number' ? t.surfaceOpacity : (isLight ? 0.94 : 0.90);
        const op1 = Math.max(minOp, Math.min(1.0, rawOp));
        const op2 = Math.min(1.0, op1 + 0.04);
        const op3 = Math.min(1.0, op1 + 0.07);

        const s1Hex = c.surface1 || (isLight ? '#F7F5F0' : '#0F172A');
        const s2Hex = c.surface2 || s1Hex;
        const s3Hex = c.surface3 || s2Hex;
        const elevHex = c.surfaceElevated || s2Hex;
        const canvasHex = c.canvas || s1Hex;

        const a1Hex = c.accentPrimary || '#38BDF8';
        const a2Hex = c.accentSecondary || '#818CF8';
        const [a1r, a1g, a1b] = parseHexRgb(a1Hex, [56, 189, 248]);
        const [a2r, a2g, a2b] = parseHexRgb(a2Hex, [129, 140, 248]);
        const accentInk = /^#[0-9a-f]{6}$/i.test(String(c.accentInk || ''))
            ? c.accentInk
            : pickReadableInk(a1Hex);

        root.setProperty('--bg-canvas', canvasHex);
        root.setProperty('--bg-glass-1', hexToRgba(s1Hex, op1));
        root.setProperty('--bg-glass-2', hexToRgba(s2Hex, op2));
        root.setProperty('--bg-glass-3', hexToRgba(s3Hex, op3));
        root.setProperty('--surface-elevated', hexToRgba(elevHex, isLight ? 0.96 : Math.min(1.0, op2 + 0.02)));

        root.setProperty('--bg-card', isLight ? 'rgba(15,23,42,0.045)' : 'rgba(255,255,255,0.05)');
        root.setProperty('--bg-card-hover', isLight ? 'rgba(15,23,42,0.095)' : 'rgba(255,255,255,0.105)');
        root.setProperty('--bg-inset', isLight ? 'rgba(15,23,42,0.065)' : 'rgba(0,0,0,0.28)');

        root.setProperty('--text-1', c.textPrimary || (isLight ? '#0F172A' : '#F8FAFC'));
        root.setProperty('--text-2', c.textSecondary || (isLight ? '#475569' : '#B6C4D8'));
        root.setProperty('--text-disabled', c.textDisabled || (isLight ? '#748192' : '#64748B'));

        const bSubtle = c.borderSubtle || (isLight ? 'rgba(15,23,42,0.10)' : 'rgba(255,255,255,0.09)');
        const bStrong = c.borderStrong || (isLight ? 'rgba(15,23,42,0.18)' : 'rgba(255,255,255,0.18)');
        root.setProperty('--border-subtle', bSubtle);
        root.setProperty('--border-strong', bStrong);
        root.setProperty('--border-rim', bStrong);

        root.setProperty('--accent-1', a1Hex);
        root.setProperty('--accent-2', a2Hex);
        root.setProperty('--accent-ink', accentInk);
        root.setProperty('--a1-rgb', `${a1r},${a1g},${a1b}`);
        root.setProperty('--a2-rgb', `${a2r},${a2g},${a2b}`);
        root.setProperty('--accent-soft', `rgba(${a1r},${a1g},${a1b},${isLight ? 0.12 : 0.14})`);
        root.setProperty('--accent-tint', `rgba(${a1r},${a1g},${a1b},${isLight ? 0.20 : 0.23})`);
        root.setProperty('--accent-ring', `rgba(${a1r},${a1g},${a1b},${isLight ? 0.44 : 0.48})`);
        root.setProperty('--accent-glow', `rgba(${a1r},${a1g},${a1b},${isLight ? 0.24 : 0.32})`);

        const stSuccess = c.stateSuccess || (isLight ? '#047857' : '#34D399');
        const stWarning = c.stateWarning || (isLight ? '#B45309' : '#FBBF24');
        const stDanger = c.stateDanger || (isLight ? '#BE123C' : '#FB7185');
        const stInfo = c.stateInfo || (isLight ? '#1D4ED8' : '#60A5FA');
        root.setProperty('--state-success', stSuccess);
        root.setProperty('--state-warning', stWarning);
        root.setProperty('--state-danger', stDanger);
        root.setProperty('--state-info', stInfo);
        root.setProperty('--success', stSuccess);
        root.setProperty('--ok', stSuccess);
        root.setProperty('--warning', stWarning);
        root.setProperty('--danger', stDanger);
        root.setProperty('--info', stInfo);

        if (typeof t.radiusSm === 'number' && Number.isFinite(t.radiusSm)) {
            root.setProperty('--radius-sm', `${t.radiusSm}px`);
        }
        if (typeof t.radiusMd === 'number' && Number.isFinite(t.radiusMd)) {
            root.setProperty('--radius-md', `${t.radiusMd}px`);
        }
        if (typeof t.radiusLg === 'number' && Number.isFinite(t.radiusLg)) {
            root.setProperty('--radius-lg', `${t.radiusLg}px`);
        }

        const shadowIntensity = typeof t.shadowIntensity === 'number' && Number.isFinite(t.shadowIntensity)
            ? Math.max(0, Math.min(1, t.shadowIntensity))
            : (isLight ? 0.22 : 0.48);
        root.setProperty('--shadow-intensity', String(shadowIntensity));

        let shadowShell = 'none';
        if (shadowIntensity > 0.001) {
            shadowShell = isLight
                ? '0 18px 44px rgba(15, 23, 42, 0.14), 0 4px 14px rgba(15, 23, 42, 0.08), inset 0 1px 0 rgba(255, 255, 255, 0.92)'
                : '0 22px 54px -14px rgba(0, 0, 0, 0.72), 0 4px 16px -4px rgba(0, 0, 0, 0.38), inset 0 1px 0 rgba(255, 255, 255, 0.22), inset 0 0 0 0.5px rgba(255, 255, 255, 0.07)';
        }
        root.setProperty('--shadow-shell', shadowShell);
        root.setProperty('--shadow-w', shadowShell);

        // Radial/Accordion palette tokens (used by Dock radial hub & expandable tiles)
        root.setProperty('--radial-orb-bg', isLight ? 'rgba(15,23,42,0.05)' : 'rgba(255,255,255,0.07)');
        root.setProperty('--radial-orb-border', isLight ? 'rgba(15,23,42,0.14)' : 'rgba(255,255,255,0.15)');
        root.setProperty('--radial-orb-hover', `rgba(${a1r},${a1g},${a1b},${isLight ? 0.16 : 0.22})`);
        root.setProperty('--radial-orbit-bg', hexToRgba(s1Hex, 0.97));
        root.setProperty('--radial-caption-bg', hexToRgba(s1Hex, 0.975));
        root.setProperty('--radial-ring-stroke', isLight ? 'rgba(15,23,42,0.20)' : 'rgba(148,163,184,0.30)');
        root.setProperty('--radial-shadow', isLight
            ? '0 18px 44px rgba(15, 23, 42, 0.14), 0 4px 14px rgba(15, 23, 42, 0.08)'
            : '0 22px 52px -10px rgba(0,0,0,0.78), 0 6px 20px -4px rgba(0,0,0,0.44)');
        root.setProperty('--acc-bg', isLight ? 'rgba(15,23,42,0.045)' : 'rgba(255,255,255,0.045)');
        root.setProperty('--acc-open-bg', `rgba(${a1r},${a1g},${a1b},${isLight ? 0.10 : 0.12})`);
    }

    function cacheSet(cacheObj, key, val) {
        if (!cacheObj || !key || typeof val !== 'string' || !val) return;
        if (typeof cacheObj.set === 'function') {
            cacheObj.set(String(key), val);
        } else if (typeof cacheObj === 'object') {
            cacheObj[String(key)] = val;
        }
    }

    function cacheGet(cacheObj, key) {
        if (!cacheObj || !key) return null;
        const k = String(key);
        if (typeof cacheObj.get === 'function') {
            const v = cacheObj.get(k);
            return typeof v === 'string' && v.length > 0 ? v : null;
        }
        if (typeof cacheObj === 'object' && Object.prototype.hasOwnProperty.call(cacheObj, k)) {
            const v = cacheObj[k];
            return typeof v === 'string' && v.length > 0 ? v : null;
        }
        return null;
    }

    function ingestIconCache(cacheObj, deltaObj) {
        if (!cacheObj || !deltaObj || typeof deltaObj !== 'object') return cacheObj;
        const source = (deltaObj.iconCacheDelta && typeof deltaObj.iconCacheDelta === 'object')
            ? deltaObj.iconCacheDelta
            : deltaObj;

        if (Array.isArray(source)) {
            for (const entry of source) {
                if (Array.isArray(entry) && entry[0] && typeof entry[1] === 'string' && entry[1].length > 0) {
                    cacheSet(cacheObj, entry[0], entry[1]);
                } else if (entry && entry.key && typeof entry.icon === 'string' && entry.icon.length > 0) {
                    cacheSet(cacheObj, entry.key, entry.icon);
                }
            }
        } else {
            for (const [k, v] of Object.entries(source)) {
                if (k && typeof v === 'string' && v.length > 0) {
                    cacheSet(cacheObj, k, v);
                }
            }
        }

        // Also ingest any inline cached items if a full payload/catalog object was passed
        const lists = [
            deltaObj.groups,
            deltaObj.trayApps,
            deltaObj.openWindows,
            deltaObj.installedApps,
            deltaObj.pinnedShortcuts,
            deltaObj.dropShelf
        ];
        for (const arr of lists) {
            if (!Array.isArray(arr)) continue;
            for (const it of arr) {
                if (it && it.iconKey && typeof it.icon === 'string' && it.icon.length > 0) {
                    cacheSet(cacheObj, it.iconKey, it.icon);
                }
            }
        }
        return cacheObj;
    }

    function resolveItemIcon(cacheObj, item) {
        if (!item || typeof item !== 'object') return null;
        const iconKey = item.iconKey ? String(item.iconKey) : '';
        const fallbackKey = item.key ? String(item.key) : '';

        if (iconKey) {
            const cached = cacheGet(cacheObj, iconKey);
            if (cached) return cached;
        }
        const inline = (typeof item.icon === 'string' && item.icon.length > 0)
            ? item.icon
            : ((typeof item.iconBase64 === 'string' && item.iconBase64.length > 0) ? item.iconBase64 : '');
        if (inline) {
            if (iconKey) cacheSet(cacheObj, iconKey, inline);
            else if (fallbackKey) cacheSet(cacheObj, fallbackKey, inline);
            return inline;
        }
        if (fallbackKey) {
            const cachedFb = cacheGet(cacheObj, fallbackKey);
            if (cachedFb) return cachedFb;
        }
        return null;
    }

    const DATA_URI_PNG_CACHE = new Map();
    const DATA_URI_OTHER_CACHE = new Map();
    const DATA_URI_CACHE_MAX = 512;

    function getDataUriCache(defaultMime) {
        return (!defaultMime || defaultMime === 'image/png') ? DATA_URI_PNG_CACHE : DATA_URI_OTHER_CACHE;
    }

    function cacheDataUri(cache, key, val) {
        if (cache.size >= DATA_URI_CACHE_MAX) {
            cache.delete(cache.keys().next().value);
        }
        cache.set(key, val);
        return val;
    }

    function toImageDataUri(raw, defaultMime) {
        if (typeof raw !== 'string') return '';
        const cache = getDataUriCache(defaultMime);
        const cacheKey = (!defaultMime || defaultMime === 'image/png') ? raw : `${defaultMime}|${raw}`;
        const cached = cache.get(cacheKey);
        if (cached !== undefined) return cached;

        const trimmed = raw.trim();
        if (!trimmed) return cacheDataUri(cache, cacheKey, '');
        if (/^data:/i.test(trimmed)) {
            const m = /^data:image\/(png|jpeg|jpg|webp|gif|bmp|x-icon|vnd\.microsoft\.icon);base64,([A-Za-z0-9+/=\s]+)$/i.exec(trimmed);
            if (!m) return cacheDataUri(cache, cacheKey, '');
            const b64 = m[2].replace(/\s+/g, '');
            if (!b64 || b64.length % 4 === 1) return cacheDataUri(cache, cacheKey, '');
            return cacheDataUri(cache, cacheKey, `data:image/${m[1].toLowerCase()};base64,${b64}`);
        }
        const clean = trimmed.replace(/\s+/g, '');
        if (!/^[A-Za-z0-9+/=]+$/.test(clean) || clean.length % 4 === 1) return cacheDataUri(cache, cacheKey, '');
        const mimeRaw = defaultMime || 'image/png';
        const mime = /^(jpeg|jpg|webp|png|gif|bmp)$/i.test(mimeRaw)
            ? `image/${mimeRaw.toLowerCase()}`
            : mimeRaw;
        return cacheDataUri(cache, cacheKey, `data:${mime};base64,${clean}`);
    }

    function createHitRectReporter(postFn) {
        const sendFn = typeof postFn === 'function'
            ? postFn
            : function (msg) {
                if (global.chrome && global.chrome.webview && typeof global.chrome.webview.postMessage === 'function') {
                    global.chrome.webview.postMessage(msg);
                }
            };
        let lastSerialized = '';

        function normalizeRect(r) {
            if (!r || typeof r !== 'object') return null;
            const x = Math.round(Number(r.x) || 0) || 0;
            const y = Math.round(Number(r.y) || 0) || 0;
            const w = Math.round(Number(r.w) || 0) || 0;
            const h = Math.round(Number(r.h) || 0) || 0;
            return { x, y, w, h };
        }

        function report(rectsOrPayload, extra) {
            const base = Array.isArray(rectsOrPayload)
                ? Object.assign({}, extra || {}, { type: 'hitRects', rects: rectsOrPayload })
                : Object.assign({}, rectsOrPayload || {}, extra || {}, { type: 'hitRects' });

            if (!Array.isArray(base.rects)) base.rects = [];
            base.rects = base.rects.map(normalizeRect).filter(Boolean);

            const serialized = JSON.stringify(base);
            if (serialized === lastSerialized) return false;
            lastSerialized = serialized;
            try {
                sendFn(base);
            } catch (_) {
                return false;
            }
            return true;
        }

        function reset() {
            lastSerialized = '';
        }

        function getLastJson() {
            return lastSerialized;
        }

        return { report, reset, getLastJson };
    }

    function buildSparklineSvg(points, opts) {
        const o = opts || {};
        const w = Number.isFinite(Number(o.width)) && Number(o.width) > 0 ? Number(o.width) : 160;
        const h = Number.isFinite(Number(o.height)) && Number(o.height) > 0 ? Number(o.height) : 32;
        const pad = Number.isFinite(Number(o.pad)) && Number(o.pad) >= 0 ? Number(o.pad) : 2;
        const color = safeCssColor(o.color) || (typeof o.color === 'string' && /^var\(--[A-Za-z0-9_-]+\)$/.test(o.color.trim()) ? o.color.trim() : 'var(--accent-1)');
        const gradId = 'spark-' + safeDomId(o.gradId || o.idSuffix || 'default');
        const strokeW = Number.isFinite(Number(o.strokeWidth)) ? Number(o.strokeWidth) : 1.8;
        const classAttr = o.className ? ` class="${escHtml(o.className)}"` : '';
        const styleAttr = o.style ? ` style="${escHtml(o.style)}"` : ` style="width:100%;height:${h}px;display:block;overflow:visible;"`;

        const arr = Array.isArray(points)
            ? points.map(Number).filter(Number.isFinite)
            : [];

        const gridHtml = o.showGrid
            ? `<line x1="0" y1="${(h * 0.25).toFixed(1)}" x2="${w}" y2="${(h * 0.25).toFixed(1)}" stroke="currentColor" stroke-opacity="0.08" stroke-dasharray="3 3"/>` +
              `<line x1="0" y1="${(h * 0.50).toFixed(1)}" x2="${w}" y2="${(h * 0.50).toFixed(1)}" stroke="currentColor" stroke-opacity="0.08" stroke-dasharray="3 3"/>` +
              `<line x1="0" y1="${(h * 0.75).toFixed(1)}" x2="${w}" y2="${(h * 0.75).toFixed(1)}" stroke="currentColor" stroke-opacity="0.08" stroke-dasharray="3 3"/>`
            : '';

        if (arr.length <= 1) {
            const fixedMax = Number(o.fixedMax) > 0 ? Number(o.fixedMax) : 0;
            const baseY = h - pad - 1;
            if (arr.length === 0) {
                return `<svg${classAttr} viewBox="0 0 ${w} ${h}" preserveAspectRatio="none"${styleAttr}>` +
                    gridHtml +
                    `<line x1="0" y1="${baseY.toFixed(1)}" x2="${w}" y2="${baseY.toFixed(1)}" stroke="${color}" stroke-width="1.2" stroke-opacity="0.38" stroke-dasharray="3 3" stroke-linecap="round"/>` +
                    `</svg>`;
            }
            const maxV = fixedMax || Math.max(10, arr[0], 1);
            const clamped = Math.max(0, Math.min(maxV, arr[0]));
            const y = h - pad - (clamped / maxV) * Math.max(1, h - pad * 2);
            const yStr = y.toFixed(1);
            return `<svg${classAttr} viewBox="0 0 ${w} ${h}" preserveAspectRatio="none"${styleAttr}>` +
                `<defs><linearGradient id="${gradId}" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="${color}" stop-opacity="0.22"/><stop offset="100%" stop-color="${color}" stop-opacity="0.01"/></linearGradient></defs>` +
                gridHtml +
                `<polygon points="0,${h} 0,${yStr} ${w},${yStr} ${w},${h}" fill="url(#${gradId})"/>` +
                `<line x1="0" y1="${yStr}" x2="${w}" y2="${yStr}" stroke="${color}" stroke-width="${strokeW}" stroke-opacity="0.72" stroke-dasharray="4 3" stroke-linecap="round"/>` +
                `<circle cx="${(w - pad - 1).toFixed(1)}" cy="${yStr}" r="2.2" fill="${color}"/>` +
                `</svg>`;
        }

        const fixedMax = Number(o.fixedMax) > 0 ? Number(o.fixedMax) : 0;
        const maxV = fixedMax || Math.max(10, ...arr);
        const spanY = Math.max(1, h - pad * 2);
        const pts = arr.map(function (v, i) {
            const x = (i / Math.max(1, arr.length - 1)) * w;
            const clamped = Math.max(0, Math.min(maxV, v));
            const y = h - pad - (clamped / maxV) * spanY;
            return `${x.toFixed(1)},${y.toFixed(1)}`;
        });
        const poly = pts.join(' ');
        const area = `0,${h} ${poly} ${w},${h}`;

        return `<svg${classAttr} viewBox="0 0 ${w} ${h}" preserveAspectRatio="none"${styleAttr}>` +
            `<defs><linearGradient id="${gradId}" x1="0" y1="0" x2="0" y2="1">` +
            `<stop offset="0%" stop-color="${color}" stop-opacity="0.34"/>` +
            `<stop offset="100%" stop-color="${color}" stop-opacity="0.02"/>` +
            `</linearGradient></defs>` +
            gridHtml +
            `<polygon points="${area}" fill="url(#${gradId})"/>` +
            `<polyline points="${poly}" fill="none" stroke="${color}" stroke-width="${strokeW}" stroke-linecap="round" stroke-linejoin="round"/>` +
            `</svg>`;
    }

    global.AuroraCommon = {
        ALL_VISUAL_STYLES,
        escHtml,
        escJsAttr,
        safeDomId,
        safeCssColor,
        parseHexRgb,
        hexToRgba,
        relativeLuminance,
        contrastRatio,
        pickReadableInk,
        applyThemeVars,
        ingestIconCache,
        resolveItemIcon,
        toImageDataUri,
        createHitRectReporter,
        normTr,
        buildSparklineSvg
    };
})(typeof window !== 'undefined' ? window : globalThis);
