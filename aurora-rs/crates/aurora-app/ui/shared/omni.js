/* ==========================================================================
 * Project Aurora — Unified Flagship OmniSearch Engine (window.AuroraOmni)
 * Shared by Crown (Win / Alt+Space) and Dock (✦ Start Button)
 * Strict CSP compliant: recursive-descent math parser, zero dynamic code execution.
 * ========================================================================== */
(function (global) {
    'use strict';

    function getCommon() {
        return global.AuroraCommon || {
            escHtml: function (s) {
                return String(s ?? '').replace(/[&<>"']/g, function (c) {
                    return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c];
                });
            },
            normTr: function (s) {
                return String(s ?? '')
                    .replace(/[İIı]/g, 'i')
                    .replace(/[Çç]/g, 'c')
                    .replace(/[Ğğ]/g, 'g')
                    .replace(/[Öö]/g, 'o')
                    .replace(/[Şş]/g, 's')
                    .replace(/[Üü]/g, 'u')
                    .toLowerCase();
            },
            resolveItemIcon: function (_cache, item) {
                return item && (item.icon || item.iconBase64) ? (item.icon || item.iconBase64) : null;
            },
            toImageDataUri: function (raw) {
                return typeof raw === 'string' && raw.startsWith('data:image/') ? raw : (raw ? 'data:image/png;base64,' + raw : '');
            },
            safeCssColor: function (raw) {
                return /^#[0-9a-f]{3,8}$/i.test(String(raw || '').trim()) ? String(raw).trim() : '';
            }
        };
    }

    const SVG = {
        search: '<svg class="svg-ic sm" viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>',
        bolt: '<svg class="svg-ic sm" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/></svg>',
        globe: '<svg class="svg-ic sm" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><line x1="2" y1="12" x2="22" y2="12"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/></svg>',
        layers: '<svg class="svg-ic sm" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><polygon points="12 2 2 7 12 12 22 7 12 2"/><polyline points="2 17 12 22 22 17"/><polyline points="2 12 12 17 22 12"/></svg>',
        desktop: '<svg class="svg-ic sm" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="3" width="20" height="14" rx="2"/><line x1="8" y1="21" x2="16" y2="21"/><line x1="12" y1="17" x2="12" y2="21"/></svg>',
        folder: '<svg class="svg-ic sm" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>',
        file: '<svg class="svg-ic sm" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/></svg>',
        settings: '<svg class="svg-ic sm" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>',
        sliders: '<svg class="svg-ic sm" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/></svg>',
        clip: '<svg class="svg-ic sm" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/><rect x="8" y="2" width="8" height="4" rx="1"/></svg>',
        copy: '<svg class="svg-ic sm" viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>',
        pin: '<svg class="svg-ic sm" viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/></svg>',
        close: '<svg class="svg-ic sm" viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>',
        palette: '<svg class="svg-ic sm" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="13.5" cy="6.5" r=".5" fill="currentColor"/><circle cx="17.5" cy="10.5" r=".5" fill="currentColor"/><circle cx="8.5" cy="7.5" r=".5" fill="currentColor"/><circle cx="6.5" cy="12.5" r=".5" fill="currentColor"/><path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z"/></svg>',
        lock: '<svg class="svg-ic sm" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="11" width="18" height="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/></svg>',
        sleep: '<svg class="svg-ic sm" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/></svg>',
        power: '<svg class="svg-ic sm" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M18.36 6.64a9 9 0 1 1-12.73 0"/><line x1="12" y1="2" x2="12" y2="12"/></svg>',
        timer: '<svg class="svg-ic sm" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="13" r="8"/><path d="M12 9v4l2 2"/><path d="M5 3 2 6"/><path d="m22 6-3-3"/><path d="M12 2v3"/></svg>',
        terminal: '<svg class="svg-ic sm" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/></svg>'
    };

    const OMNI_TABS = [
        { id: 'all', label: 'Tümü' },
        { id: 'apps', label: 'Uygulamalar' },
        { id: 'windows', label: 'Pencereler' },
        { id: 'files', label: 'Dosyalar' },
        { id: 'commands', label: 'Komutlar' }
    ];

    function normalizeFilterId(raw) {
        const s = String(raw || 'all').toLowerCase();
        if (s === 'app' || s === 'apps') return 'apps';
        if (s === 'win' || s === 'wins' || s === 'window' || s === 'windows') return 'windows';
        if (s === 'file' || s === 'files') return 'files';
        if (s === 'cmd' || s === 'cmds' || s === 'command' || s === 'commands' || s === 'setting' || s === 'settings') return 'commands';
        return 'all';
    }

    /* ── Zero-eval Pure Recursive-Descent Math Evaluator ── */
    function normalizeMathInput(expr) {
        let s = String(expr || '').trim()
            .replace(/×/g, '*')
            .replace(/÷/g, '/')
            .replace(/−/g, '-');
        if (!s || s.length > 128) return '';
        // Strip thousands grouping commas like 1,000 or 1,234,567.89 before decimal commas
        s = s.replace(/\b(\d{1,3}(?:,\d{3})+)(?=\.\d+|\b)/g, function (m) {
            return m.replace(/,/g, '');
        });
        // Convert remaining decimal commas (e.g. 12,5 -> 12.5)
        s = s.replace(/(\d),(\d)/g, '$1.$2');
        return s;
    }

    function evalMathAst(expr) {
        const s = normalizeMathInput(expr);
        if (!s) return null;

        const tokens = [];
        let i = 0;
        while (i < s.length) {
            const ch = s[i];
            if (/\s/.test(ch)) { i++; continue; }
            if (/[0-9.]/.test(ch)) {
                let num = '';
                let dotSeen = false;
                while (i < s.length && /[0-9.]/.test(s[i])) {
                    if (s[i] === '.') {
                        if (dotSeen) return null;
                        dotSeen = true;
                    }
                    num += s[i++];
                }
                if (num === '.') return null;
                const v = Number(num);
                if (!Number.isFinite(v)) return null;
                tokens.push({ t: 'num', v });
                continue;
            }
            if (/[a-zA-Z]/.test(ch)) {
                let id = '';
                while (i < s.length && /[a-zA-Z0-9_]/.test(s[i])) id += s[i++];
                const low = id.toLowerCase();
                if (low === 'pi') tokens.push({ t: 'num', v: Math.PI });
                else if (low === 'e') tokens.push({ t: 'num', v: Math.E });
                else if (low === 'of') tokens.push({ t: 'of' });
                else tokens.push({ t: 'id', v: low });
                continue;
            }
            if ('+-*/%^()'.includes(ch)) {
                tokens.push({ t: 'op', v: ch });
                i++;
                continue;
            }
            return null;
        }
        if (tokens.length === 0) return null;
        const hasMathOp = tokens.some(function (tk) {
            return (tk.t === 'op' && '+-*/%^'.includes(tk.v)) || tk.t === 'id' || tk.t === 'of';
        });
        if (!hasMathOp) return null;

        let pos = 0;
        function peek(offset) { return tokens[pos + (offset || 0)] || null; }
        function consume() { return tokens[pos++] || null; }

        const funcs = {
            sqrt: Math.sqrt,
            abs: Math.abs,
            round: Math.round,
            floor: Math.floor,
            ceil: Math.ceil,
            sin: Math.sin,
            cos: Math.cos,
            tan: Math.tan,
            log: Math.log10,
            ln: Math.log
        };

        // Returns { val: number, pctOperand: boolean }
        function parseExpr() {
            const first = parseTerm();
            if (!first) return null;
            let left = first.val;
            while (peek() && peek().t === 'op' && (peek().v === '+' || peek().v === '-')) {
                const op = consume().v;
                const right = parseTerm();
                if (!right) return null;
                if (right.pctOperand) {
                    const delta = left * right.val;
                    left = op === '+' ? (left + delta) : (left - delta);
                } else {
                    left = op === '+' ? (left + right.val) : (left - right.val);
                }
            }
            return { val: left, pctOperand: false };
        }

        function isBinaryModuloAt(tkPct, nextTk) {
            if (!tkPct || tkPct.t !== 'op' || tkPct.v !== '%') return false;
            if (!nextTk) return false;
            return nextTk.t === 'num' || nextTk.t === 'id' || (nextTk.t === 'op' && (nextTk.v === '(' || nextTk.v === '+' || nextTk.v === '-'));
        }

        function parseTerm() {
            const first = parsePow();
            if (!first) return null;
            let left = first.val;
            let pctOperand = first.pctOperand;
            while (peek()) {
                const tk = peek();
                if (tk.t === 'op' && (tk.v === '*' || tk.v === '/')) {
                    const op = consume().v;
                    const right = parsePow();
                    if (!right) return null;
                    if (op === '/' && right.val === 0) return null;
                    left = op === '*' ? (left * right.val) : (left / right.val);
                    pctOperand = false;
                } else if (tk.t === 'op' && tk.v === '%' && isBinaryModuloAt(tk, peek(1))) {
                    consume();
                    const right = parsePow();
                    if (!right || right.val === 0) return null;
                    left = left % right.val;
                    pctOperand = false;
                } else if (tk.t === 'of') {
                    consume();
                    const right = parsePow();
                    if (!right) return null;
                    left = left * right.val;
                    pctOperand = false;
                } else {
                    break;
                }
            }
            return { val: left, pctOperand };
        }

        function parsePow() {
            const base = parseUnary();
            if (!base) return null;
            if (peek() && peek().t === 'op' && peek().v === '^') {
                consume();
                const exp = parsePow();
                if (!exp) return null;
                return { val: Math.pow(base.val, exp.val), pctOperand: false };
            }
            return base;
        }

        function parseUnary() {
            if (peek() && peek().t === 'op' && (peek().v === '+' || peek().v === '-')) {
                const op = consume().v;
                const inner = parseUnary();
                if (!inner) return null;
                return { val: op === '-' ? -inner.val : inner.val, pctOperand: inner.pctOperand };
            }
            return parsePostfix();
        }

        function parsePostfix() {
            const node = parsePrimary();
            if (!node) return null;
            if (peek() && peek().t === 'op' && peek().v === '%' && !isBinaryModuloAt(peek(), peek(1))) {
                consume();
                return { val: node.val / 100, pctOperand: true };
            }
            return node;
        }

        function parsePrimary() {
            const tk = consume();
            if (!tk) return null;
            if (tk.t === 'num') return { val: tk.v, pctOperand: false };
            if (tk.t === 'id' && Object.prototype.hasOwnProperty.call(funcs, tk.v)) {
                if (!peek() || peek().t !== 'op' || peek().v !== '(') return null;
                consume();
                const arg = parseExpr();
                if (!arg || !peek() || peek().t !== 'op' || peek().v !== ')') return null;
                consume();
                const res = funcs[tk.v](arg.val);
                if (!Number.isFinite(res)) return null;
                return { val: res, pctOperand: false };
            }
            if (tk.t === 'op' && tk.v === '(') {
                const inner = parseExpr();
                if (!inner || !peek() || peek().t !== 'op' || peek().v !== ')') return null;
                consume();
                return { val: inner.val, pctOperand: false };
            }
            return null;
        }

        const out = parseExpr();
        if (!out || pos !== tokens.length || !Number.isFinite(out.val)) return null;
        const cleanVal = Math.round(out.val * 1e10) / 1e10;
        return Number.isFinite(cleanVal) ? cleanVal : null;
    }

    function formatMathNumber(val) {
        if (Number.isInteger(val)) return String(val);
        return String(Number(val.toFixed(6)));
    }

    function tryEvalMath(q) {
        const val = evalMathAst(q);
        if (val === null) return null;
        const fmt = formatMathNumber(val);
        return {
            kind: 'smart',
            badge: 'HESAP',
            title: fmt,
            subtitle: `${String(q || '').trim()} = ${fmt} · Enter: Kopyala`,
            copyText: fmt,
            value: val
        };
    }

    /* ── Unit Converter ── */
    function tryConvertUnit(q) {
        const m = String(q || '').trim().match(/^(-?\d+(?:[.,]\d+)?)\s*([a-zA-ZçğıöşüÇĞİÖŞÜ°/]+)\s*(?:to|in|->|=|>|kac|kaç)\s*([a-zA-ZçğıöşüÇĞİÖŞÜ°/]+)$/i);
        if (!m) return null;
        const num = parseFloat(m[1].replace(',', '.'));
        if (!Number.isFinite(num)) return null;
        const { normTr } = getCommon();
        const u1 = normTr(m[2].replace('°', ''));
        const u2 = normTr(m[3].replace('°', ''));
        if (u1 === u2) return null;

        const linearGroups = [
            { mm: 0.001, cm: 0.01, m: 1, km: 1000, in: 0.0254, inc: 0.0254, ft: 0.3048, yd: 0.9144, mi: 1609.344, mil: 1609.344 },
            { mg: 0.001, g: 1, gr: 1, kg: 1000, ton: 1e6, lb: 453.59237, lbs: 453.59237, oz: 28.349523 },
            { b: 1, byte: 1, kb: 1024, mb: 1048576, gb: 1073741824, tb: 1099511627776, kib: 1024, mib: 1048576, gib: 1073741824, tib: 1099511627776 },
            { ms: 1, 'm/s': 1, kmh: 1 / 3.6, 'km/h': 1 / 3.6, mph: 0.44704, knot: 0.514444 },
            { s: 1, sn: 1, sec: 1, min: 60, dk: 60, h: 3600, hr: 3600, sa: 3600, saat: 3600, d: 86400, gun: 86400 }
        ];
        for (const grp of linearGroups) {
            if (Object.prototype.hasOwnProperty.call(grp, u1) && Object.prototype.hasOwnProperty.call(grp, u2)) {
                const res = (num * grp[u1]) / grp[u2];
                const fmt = Math.abs(res) >= 100 ? String(Number(res.toFixed(2))) : String(Number(res.toFixed(4)));
                return {
                    kind: 'smart',
                    badge: 'BİRİM',
                    title: `${fmt} ${m[3]}`,
                    subtitle: `${num} ${m[2]} = ${fmt} ${m[3]} · Enter: Kopyala`,
                    copyText: fmt
                };
            }
        }
        const tempAlias = { c: 'c', cel: 'c', celsius: 'c', f: 'f', fah: 'f', fahrenheit: 'f', k: 'k', kelvin: 'k' };
        if (tempAlias[u1] && tempAlias[u2]) {
            const a = tempAlias[u1];
            const b = tempAlias[u2];
            const c = a === 'c' ? num : (a === 'f' ? ((num - 32) * 5) / 9 : num - 273.15);
            const res = b === 'c' ? c : (b === 'f' ? (c * 9) / 5 + 32 : c + 273.15);
            const fmt = String(Number(res.toFixed(2)));
            return {
                kind: 'smart',
                badge: 'SICAKLIK',
                title: `${fmt}°${b.toUpperCase()}`,
                subtitle: `${num}°${a.toUpperCase()} = ${fmt}°${b.toUpperCase()} · Enter: Kopyala`,
                copyText: fmt
            };
        }
        return null;
    }

    /* ── Live FX Currency Converter ── */
    function tryConvertCurrency(q, state) {
        const mk = (state && state.market) || {};
        const usdTry = mk.usdTry > 0 ? mk.usdTry : 34.5;
        const eurTry = mk.eurTry > 0 ? mk.eurTry : usdTry * 1.08;
        const gbpTry = mk.gbpTry > 0 ? mk.gbpTry : usdTry * 1.27;
        const btcTry = mk.btcUsd > 0 ? mk.btcUsd * usdTry : 90000 * usdTry;
        const rates = {
            try: 1, tl: 1,
            usd: usdTry, '$': usdTry, dolar: usdTry,
            eur: eurTry, '€': eurTry, euro: eurTry,
            gbp: gbpTry, '£': gbpTry, sterlin: gbpTry,
            btc: btcTry, '₿': btcTry
        };
        const { normTr } = getCommon();
        const m = normTr(q).trim().match(/^(\d+(?:[.,]\d+)?)\s*(try|tl|usd|dolar|\$|eur|euro|€|gbp|sterlin|£|btc|₿)(?:\s*(?:to|in|->|=|>|kac)?\s*(try|tl|usd|dolar|\$|eur|euro|€|gbp|sterlin|£|btc|₿))?$/i);
        if (!m) return null;
        const amount = parseFloat(m[1].replace(',', '.'));
        if (!Number.isFinite(amount)) return null;
        const fromKey = m[2];
        const toKey = m[3] || (fromKey === 'try' || fromKey === 'tl' ? 'usd' : 'try');
        if (!(fromKey in rates) || !(toKey in rates) || fromKey === toKey) return null;
        const res = (amount * rates[fromKey]) / rates[toKey];
        const fmt = toKey === 'btc' ? res.toFixed(6) : res.toFixed(2);
        const normCode = function (k) {
            return k.toUpperCase().replace('$', 'USD').replace('€', 'EUR').replace('£', 'GBP').replace('₿', 'BTC');
        };
        const toDisp = normCode(toKey);
        const fromDisp = normCode(fromKey);
        return {
            kind: 'smart',
            badge: mk.valid ? 'CANLI KUR' : 'TAHMİNİ KUR',
            title: `${fmt} ${toDisp}`,
            subtitle: `${amount} ${fromDisp} ≈ ${fmt} ${toDisp} · Enter: Kopyala`,
            copyText: fmt
        };
    }

    /* ── DST-Aware World Clock ── */
    const WORLD_ZONES = {
        ist: { tz: 'Europe/Istanbul', label: 'İstanbul' },
        istanbul: { tz: 'Europe/Istanbul', label: 'İstanbul' },
        ankara: { tz: 'Europe/Istanbul', label: 'Ankara' },
        tr: { tz: 'Europe/Istanbul', label: 'Türkiye' },
        lon: { tz: 'Europe/London', label: 'Londra' },
        london: { tz: 'Europe/London', label: 'Londra' },
        londra: { tz: 'Europe/London', label: 'Londra' },
        uk: { tz: 'Europe/London', label: 'Birleşik Krallık' },
        nyc: { tz: 'America/New_York', label: 'New York' },
        ny: { tz: 'America/New_York', label: 'New York' },
        'new york': { tz: 'America/New_York', label: 'New York' },
        est: { tz: 'America/New_York', label: 'US Eastern' },
        la: { tz: 'America/Los_Angeles', label: 'Los Angeles' },
        sf: { tz: 'America/Los_Angeles', label: 'San Francisco' },
        pst: { tz: 'America/Los_Angeles', label: 'US Pacific' },
        chi: { tz: 'America/Chicago', label: 'Chicago' },
        tok: { tz: 'Asia/Tokyo', label: 'Tokyo' },
        tokyo: { tz: 'Asia/Tokyo', label: 'Tokyo' },
        jp: { tz: 'Asia/Tokyo', label: 'Japonya' },
        ber: { tz: 'Europe/Berlin', label: 'Berlin' },
        berlin: { tz: 'Europe/Berlin', label: 'Berlin' },
        de: { tz: 'Europe/Berlin', label: 'Almanya' },
        par: { tz: 'Europe/Paris', label: 'Paris' },
        paris: { tz: 'Europe/Paris', label: 'Paris' },
        fr: { tz: 'Europe/Paris', label: 'Fransa' },
        syd: { tz: 'Australia/Sydney', label: 'Sidney' },
        sydney: { tz: 'Australia/Sydney', label: 'Sidney' },
        au: { tz: 'Australia/Sydney', label: 'Avustralya' },
        dub: { tz: 'Asia/Dubai', label: 'Dubai' },
        dubai: { tz: 'Asia/Dubai', label: 'Dubai' },
        sin: { tz: 'Asia/Singapore', label: 'Singapur' },
        seo: { tz: 'Asia/Seoul', label: 'Seul' },
        utc: { tz: 'UTC', label: 'UTC' },
        gmt: { tz: 'UTC', label: 'GMT' }
    };

    function getTzOffsetLabel(tz, now) {
        try {
            const parts = new Intl.DateTimeFormat('en-US', { timeZone: tz, timeZoneName: 'shortOffset' }).formatToParts(now);
            const found = parts.find(function (p) { return p.type === 'timeZoneName'; });
            return found ? found.value.replace('GMT', 'UTC') : 'UTC';
        } catch (_) {
            return 'UTC';
        }
    }

    function tryEvalWorldClock(q) {
        const { normTr } = getCommon();
        const cleaned = normTr(q).trim();
        let key = '';
        const prefixM = cleaned.match(/^(?:time|saat|world|dunya)\s+([a-z\s]+)$/);
        const suffixM = !prefixM ? cleaned.match(/^([a-z\s]+)\s+(?:time|saat)$/) : null;
        if (prefixM) key = prefixM[1].trim();
        else if (suffixM) key = suffixM[1].trim();
        else if (Object.prototype.hasOwnProperty.call(WORLD_ZONES, cleaned)) key = cleaned;

        const entry = WORLD_ZONES[key];
        if (!entry) return null;
        const now = new Date();
        const timeStr = new Intl.DateTimeFormat('tr-TR', {
            timeZone: entry.tz,
            hour: '2-digit',
            minute: '2-digit',
            second: '2-digit'
        }).format(now);
        const dateStr = new Intl.DateTimeFormat('tr-TR', {
            timeZone: entry.tz,
            weekday: 'short',
            day: 'numeric',
            month: 'short'
        }).format(now);
        const offsetStr = getTzOffsetLabel(entry.tz, now);
        return {
            kind: 'smart',
            badge: `SAAT • ${offsetStr}`,
            title: `${entry.label}: ${timeStr}`,
            subtitle: `${entry.tz} · ${dateStr} · Enter: Kopyala`,
            copyText: timeStr
        };
    }

    /* ── Color Swatch Preview Card ── */
    function tryParseColor(q) {
        const t = String(q || '').trim();
        const hexM = t.match(/^#([0-9a-f]{3}|[0-9a-f]{6})$/i);
        let r, g, b, hex;
        if (hexM) {
            let h = hexM[1];
            if (h.length === 3) h = h.split('').map(function (c) { return c + c; }).join('');
            r = parseInt(h.slice(0, 2), 16);
            g = parseInt(h.slice(2, 4), 16);
            b = parseInt(h.slice(4, 6), 16);
            hex = `#${h.toUpperCase()}`;
        } else {
            const rgbM = t.match(/^rgb\(\s*(\d{1,3})\s*,\s*(\d{1,3})\s*,\s*(\d{1,3})\s*\)$/i);
            if (!rgbM) return null;
            r = Math.min(255, Number(rgbM[1]));
            g = Math.min(255, Number(rgbM[2]));
            b = Math.min(255, Number(rgbM[3]));
            hex = '#' + [r, g, b].map(function (x) { return x.toString(16).padStart(2, '0'); }).join('').toUpperCase();
        }
        const max = Math.max(r, g, b) / 255;
        const min = Math.min(r, g, b) / 255;
        const l = (max + min) / 2;
        let h = 0, s = 0;
        if (max !== min) {
            const d = max - min;
            s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
            const rn = r / 255, gn = g / 255, bn = b / 255;
            h = max === rn
                ? ((gn - bn) / d + (gn < bn ? 6 : 0))
                : (max === gn ? ((bn - rn) / d + 2) : ((rn - gn) / d + 4));
            h /= 6;
        }
        const hslStr = `hsl(${Math.round(h * 360)}, ${Math.round(s * 100)}%, ${Math.round(l * 100)}%)`;
        const rgbStr = `rgb(${r}, ${g}, ${b})`;
        return {
            kind: 'smart',
            badge: 'RENK',
            swatch: hex,
            title: `${hex} · ${rgbStr}`,
            subtitle: `${hslStr} · Enter: HEX Kopyala`,
            copyText: hex
        };
    }

    function buildSmartCard(q, state) {
        const trimmed = String(q || '').trim();
        if (!trimmed || trimmed.startsWith('>')) return null;

        const webM = trimmed.match(/^(g|yt|gh)\s+(.+)$/i);
        if (webM) {
            const prefix = webM[1].toLowerCase();
            const term = webM[2].trim();
            const engines = {
                g: { name: 'Google', url: `https://www.google.com/search?q=${encodeURIComponent(term)}` },
                yt: { name: 'YouTube', url: `https://www.youtube.com/results?search_query=${encodeURIComponent(term)}` },
                gh: { name: 'GitHub', url: `https://github.com/search?q=${encodeURIComponent(term)}` }
            };
            const eng = engines[prefix];
            return {
                kind: 'smart-web',
                badge: eng.name.toUpperCase(),
                title: `${eng.name}: "${term}"`,
                subtitle: 'Tarayıcıda ara · Enter',
                url: eng.url
            };
        }

        const hasExplicitScheme = /^https?:\/\/\S+$/i.test(trimmed);
        const isWwwUrl = /^www\.[a-z0-9-]+(\.[a-z0-9-]+)+(\/\S*)?$/i.test(trimmed);
        const isLocalhost = /^localhost:\d+(?:\/\S*)?$/i.test(trimmed);
        const isBareDomain = /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9-]+)*\.(com|org|net|io|dev|app|ai|tr|edu|gov|co|me|tv|gg|info|biz|xyz|tech|cloud|uk|de|fr|nl|jp|ca|au)(?:\/\S*)?$/i.test(trimmed);
        if ((hasExplicitScheme || isWwwUrl || isLocalhost || isBareDomain) && !/\s/.test(trimmed)) {
            const url = /^https?:\/\//i.test(trimmed)
                ? trimmed
                : (isLocalhost ? `http://${trimmed}` : `https://${trimmed}`);
            return {
                kind: 'smart-web',
                badge: 'WEB URL',
                title: url,
                subtitle: 'Bağlantıyı tarayıcıda aç · Enter',
                url
            };
        }

        return tryParseColor(trimmed)
            || tryConvertCurrency(trimmed, state)
            || tryConvertUnit(trimmed)
            || tryEvalWorldClock(trimmed)
            || tryEvalMath(trimmed);
    }

    function prepareSearchMeta(titleRaw, subRaw, kwRaw) {
        const { normTr } = getCommon();
        const normTitle = normTr(titleRaw);
        const normSub = normTr(subRaw);
        const normKw = normTr(kwRaw);
        const words = normTitle ? normTitle.split(/[\s\-_./\\()]+/).filter(Boolean) : [];
        let acronym = '';
        for (let i = 0; i < words.length; i++) {
            acronym += words[i][0];
        }
        return { normTitle, normSub, normKw, words, acronym };
    }

    function scorePrepared(meta, qNorm, tokens, frecencyBoost) {
        if (!qNorm) return frecencyBoost || 0;
        const normTitle = meta.normTitle;
        const normSub = meta.normSub;
        const normKw = meta.normKw;

        let base = 0;
        if (normTitle === qNorm) base = 1000;
        else if (normTitle.startsWith(qNorm)) base = 780;
        else {
            const words = meta.words;
            let wordPrefix = false;
            for (let i = 0; i < words.length; i++) {
                if (words[i].startsWith(qNorm)) {
                    wordPrefix = true;
                    break;
                }
            }
            if (wordPrefix) base = 650;
            else if (qNorm.length >= 2 && meta.acronym.startsWith(qNorm)) base = 590;
            else if (normTitle.includes(qNorm)) base = 440;
            else if (normKw && normKw.includes(qNorm)) base = 390;
            else if (normSub && normSub.includes(qNorm)) base = 310;
            else if (tokens.length > 1 && tokens.every(function (t) {
                return normTitle.includes(t) || normKw.includes(t) || normSub.includes(t);
            })) {
                base = 370;
            } else if (qNorm.length >= 3) {
                let ti = 0;
                for (let i = 0; i < normTitle.length && ti < qNorm.length; i++) {
                    if (normTitle[i] === qNorm[ti]) ti++;
                }
                if (ti === qNorm.length) base = 210;
            }
        }
        if (base === 0) return 0;
        return base + Math.min(280, (Number(frecencyBoost) || 0) * 35);
    }

    function scoreMatch(titleRaw, subRaw, kwRaw, qNorm, tokens, frecencyBoost) {
        if (!qNorm) return frecencyBoost || 0;
        return scorePrepared(prepareSearchMeta(titleRaw, subRaw, kwRaw), qNorm, tokens, frecencyBoost);
    }

    function cleanWindowTitle(title, appName) {
        let t = String(title || '').trim();
        if (!t) return appName || 'Pencere';
        if (appName && t.length > appName.length + 3) {
            const suf1 = ' - ' + appName;
            const suf2 = ' — ' + appName;
            if (t.endsWith(suf1)) t = t.slice(0, -suf1.length).trim();
            else if (t.endsWith(suf2)) t = t.slice(0, -suf2.length).trim();
        }
        return t || appName || 'Pencere';
    }

    /* ── Unified Controller Factory ── */
    function createController(config) {
        const cfg = config || {};
        const getState = typeof cfg.getState === 'function' ? cfg.getState : function () { return null; };
        const getCatalog = typeof cfg.getCatalog === 'function' ? cfg.getCatalog : function () { return null; };
        const getIconCache = typeof cfg.getIconCache === 'function' ? cfg.getIconCache : function () { return null; };
        const postAction = typeof cfg.postAction === 'function'
            ? cfg.postAction
            : function (action, payload) {
                try {
                    global.chrome.webview.postMessage(Object.assign({ action }, payload || {}));
                } catch (_) {}
            };

        function resolveEl(elOrSel) {
            if (!elOrSel) return null;
            if (typeof elOrSel === 'string') return document.querySelector(elOrSel);
            return elOrSel;
        }

        const containerEl = resolveEl(cfg.containerEl);
        let inputEl = resolveEl(cfg.inputEl);
        let tabsEl = resolveEl(cfg.tabsEl);
        let listEl = resolveEl(cfg.listEl);
        let footerEl = resolveEl(cfg.footerEl);
        let clearBtnEl = null;

        let open = false;
        let query = '';
        let filter = 'all';
        let selIdx = 0;
        let currentItems = [];
        let fileSearchSeq = 0;
        let fileSearchTimer = null;
        let latestFileHits = [];
        let latestFileHitsQuery = '';
        let pendingFileQuery = '';
        let armedPowerId = '';
        let armedPowerTimer = null;

        let renderRafId = null;
        let pendingResetScroll = false;
        let isComposing = false;
        let lastRenderSig = '';
        let lastRefreshSig = '';
        let activeSelEl = null;
        let hasAppGrid = false;
        let tabsRendered = false;
        let footerRendered = false;
        let lastRenderedFilter = '';
        let lastPointerX = -1;
        let lastPointerY = -1;
        let suppressHoverUntil = 0;

        let cachedInstalledRef = null;
        let cachedInstalledLen = -1;
        let cachedInstalledFirst = '';
        let cachedInstalledLast = '';
        let indexedSettingsTools = [];
        let indexedApps = [];

        let cachedQuickCmds = null;
        let cachedQuickCmdsThemeCount = -1;

        let cachedThemesRef = null;
        let cachedThemesLen = -1;
        let indexedThemes = [];

        let cachedProfilesRef = null;
        let cachedProfilesLen = -1;
        let indexedProfiles = [];

        function getTabsHtml() {
            const { escHtml } = getCommon();
            return OMNI_TABS.map(function (t) {
                const active = filter === t.id ? ' active' : '';
                return `<button type="button" class="omni-chip${active}" data-omni-filter="${escHtml(t.id)}">${escHtml(t.label)}</button>`;
            }).join('');
        }

        function getFooterHtml() {
            return `
                <span style="display:flex;gap:8px;flex-wrap:wrap;align-items:center;">
                    <span><span class="omni-kbd">↑↓</span> Gezin</span>
                    <span><span class="omni-kbd">Enter</span> Çalıştır</span>
                    <span><span class="omni-kbd">Tab</span> Sekme</span>
                </span>
                <span>g · yt · gh · &gt; Tema · &gt; Kilit</span>
            `;
        }

        function ensureScaffold() {
            if (!containerEl) return;
            containerEl.classList.add('aurora-omni');
            if (inputEl && listEl) return;

            containerEl.innerHTML = `
                <div class="omni-input-wrap">
                    <span style="color:var(--accent-1);display:inline-flex;flex-shrink:0;">${SVG.search}</span>
                    <input data-omni-input type="text" autocomplete="off"
                           placeholder="Uygulama, pencere, dosya, hesap (150 + 20%), kur (100 usd), saat (ist), > komut..." />
                    <button type="button" class="omni-act-btn" data-omni-clear style="display:none;" title="Temizle">${SVG.close}</button>
                    <span class="omni-kbd">ESC</span>
                </div>
                <div class="omni-filters" data-omni-tabs></div>
                <div class="omni-scroll-body" data-omni-list></div>
                <div class="omni-foot" data-omni-footer></div>
            `;
            inputEl = containerEl.querySelector('[data-omni-input]');
            clearBtnEl = containerEl.querySelector('[data-omni-clear]');
            tabsEl = containerEl.querySelector('[data-omni-tabs]');
            listEl = containerEl.querySelector('[data-omni-list]');
            footerEl = containerEl.querySelector('[data-omni-footer]');

            if (tabsEl) {
                tabsEl.classList.add('omni-filters');
                tabsEl.innerHTML = getTabsHtml();
                tabsRendered = true;
                lastRenderedFilter = filter;
            }
            if (footerEl) {
                footerEl.classList.add('omni-foot');
                footerEl.innerHTML = getFooterHtml();
                footerRendered = true;
            }
        }

        function getInstalledAppsList(st, cat) {
            if (typeof cfg.getInstalledApps === 'function') {
                const res = cfg.getInstalledApps();
                if (Array.isArray(res)) return res;
            }
            if (cat && Array.isArray(cat.installedApps)) return cat.installedApps;
            if (st && Array.isArray(st.installedApps)) return st.installedApps;
            return [];
        }

        function getThemesList(st, cat) {
            if (typeof cfg.getThemes === 'function') {
                const res = cfg.getThemes();
                if (Array.isArray(res) && res.length > 0) return res;
            }
            if (st && Array.isArray(st.themes) && st.themes.length > 0) return st.themes;
            if (cat && Array.isArray(cat.themes) && cat.themes.length > 0) return cat.themes;
            return [];
        }

        function getFrecencyMap(st, cat) {
            if (typeof cfg.getFrecency === 'function') {
                const res = cfg.getFrecency();
                if (res && typeof res === 'object') return res;
            }
            if (cat && cat.frecency && typeof cat.frecency === 'object') return cat.frecency;
            if (st && st.frecency && typeof st.frecency === 'object') return st.frecency;
            return {};
        }

        function bumpFrecency(path) {
            if (!path) return;
            const cat = getCatalog();
            if (cat) {
                if (!cat.frecency) cat.frecency = {};
                cat.frecency[path] = (Number(cat.frecency[path]) || 0) + 1;
            }
        }

        function openSettingsSection(section) {
            if (typeof cfg.onOpenSettings === 'function') {
                cfg.onOpenSettings(section || 'appearance');
            } else {
                postAction('openSettings', { section: section || 'appearance' });
            }
        }

        function openToolsTab(tab) {
            if (typeof cfg.onOpenTools === 'function') {
                cfg.onOpenTools(tab || 'shelf');
            } else {
                postAction('openToolsHub', { tab: tab || 'shelf' });
            }
        }

        function buildQuickCommands(st, themeList) {
            const cmds = [
                // Power commands
                { id: 'pwr-lock', badge: 'Güç', title: 'Kilit — Ekranı Kilitle', sub: '> Kilit · Windows oturumunu kilitle', kw: 'kilit kilitle lock oturum', svgIcon: SVG.lock, run: function () { postAction('lockPc'); } },
                { id: 'pwr-sleep', badge: 'Güç', title: 'Uyku — Bilgisayarı Uyut', sub: '> Uyku · Güç tasarrufu uykusu', kw: 'uyku sleep mod', svgIcon: SVG.sleep, run: function () { postAction('sleepPc'); } },
                { id: 'pwr-display-off', badge: 'Güç', title: 'Ekran Kapat', sub: '> Ekran Kapat · Monitörleri bekleme moduna al', kw: 'ekran kapat display off monitor', svgIcon: SVG.desktop, run: function () { postAction('systemPower', { action: 'display_off' }); } },
                { id: 'pwr-restart', badge: 'Güç', title: 'Yeniden Başlat', sub: '> Yeniden Başlat · Güvenli çift onaylı yeniden başlatma', kw: 'yeniden baslat restart reboot', svgIcon: SVG.power, needsArm: true, run: function () { postAction('restartPc'); } },
                { id: 'pwr-shutdown', badge: 'Güç', title: 'Kapat — Bilgisayarı Kapat', sub: '> Kapat · Güvenli çift onaylı kapatma', kw: 'kapat shutdown bilgisayari kapat', svgIcon: SVG.power, needsArm: true, run: function () { postAction('shutdownPc'); } },

                // Aurora Settings Tabs
                { id: 'set-appearance', badge: 'Ayarlar', title: 'Aurora Ayarlar: Görünüm & Tema Stüdyosu', sub: '14 tema, kabuk mimarisi ve renk özelleştirme', kw: 'aurora ayarlar gorunum tema studyo appearance', svgIcon: SVG.settings, run: function () { openSettingsSection('appearance'); } },
                { id: 'set-taskbar', badge: 'Ayarlar', title: 'Aurora Ayarlar: Görev Çubuğu & Dock', sub: 'Konum, yoğunluk, kaçınma ve davranış ayarları', kw: 'ayarlar dock gorev cubugu taskbar kenar', svgIcon: SVG.sliders, run: function () { openSettingsSection('taskbar'); } },
                { id: 'set-widgets', badge: 'Widget', title: 'Widget Stüdyosu (Dock & Masaüstü)', sub: 'Alt Dock widgetları ve Masaüstü Widget Galerisi', kw: 'widget studio galeri masaustu saat muzik ai kota', svgIcon: SVG.layers, run: function () { openSettingsSection('widgets'); } },
                { id: 'set-profiles', badge: 'Ayarlar', title: 'Aurora Ayarlar: Çalışma Profilleri', sub: 'İş, Oyun, Odak profillerini yönet', kw: 'ayarlar profil profiles calisma modu', svgIcon: SVG.settings, run: function () { openSettingsSection('windows'); } },
                { id: 'set-system', badge: 'Ayarlar', title: 'Aurora Ayarlar: Sistem & Tanılama', sub: 'Güncelleme, yedekleme, kısayollar ve onarım', kw: 'ayarlar sistem tanilama guncelleme yedek', svgIcon: SVG.settings, run: function () { openSettingsSection('system'); } },

                // Tools (OCR / Renk / GIF / Shelf / Clipboard)
                { id: 'tool-ocr', badge: 'Araçlar', title: 'Ekrandan Metin Yakala (Çevrimdışı OCR)', sub: 'Görsel veya videodan anında metin kopyala', kw: 'ocr metin yakala tara yazi kopyala', svgIcon: SVG.bolt, run: function () { postAction('startScreenOcr'); } },
                { id: 'tool-color', badge: 'Araçlar', title: 'Ekrandan Renk Seç (Damlalık HEX / RGB)', sub: 'Canlı büyüteçle piksel rengi yakala', kw: 'renk sec damlalik color picker eyedropper hex', svgIcon: SVG.palette, run: function () { postAction('startColorPicker'); } },
                { id: 'tool-gif', badge: 'Araçlar', title: 'Ekran GIF Kaydedici Başlat', sub: 'Seçili alanı animasyonlu GIF olarak kaydet', kw: 'gif kaydet ekran kaydi video', svgIcon: SVG.bolt, run: function () { postAction('startGifRecording'); } },
                { id: 'tool-shelf', badge: 'Araçlar', title: 'Dosya Rafını Aç (Drop Shelf)', sub: 'Sürükle-bırak dosya rafı ve QR paylaşım', kw: 'raf shelf dosya surukle qr paylas', svgIcon: SVG.folder, run: function () { openToolsTab('shelf'); } },
                { id: 'tool-clip', badge: 'Araçlar', title: 'Kalıcı Pano Kasasını Aç (Clipboard)', sub: 'Kopyalanan metin ve görsel geçmişi', kw: 'pano clipboard kasa kopya gecmis', svgIcon: SVG.clip, run: function () { openToolsTab('clipboard'); } },

                // Dock / Widget / System Actions
                { id: 'act-dock-edit', badge: 'Dock', title: 'Alt Dock Widget Düzenleme Modu', sub: 'Dock widgetlarını sürükle-bırak ile düzenle', kw: 'dock duzenle edit mode widget tasi', svgIcon: SVG.sliders, run: function () { postAction('setDockEditMode', { active: true }); } },
                { id: 'act-widget-edit', badge: 'Widget', title: 'Masaüstü Widget Düzenleme Modu', sub: '16px manyetik ızgarada widgetları taşı', kw: 'masaustu widget duzenle edit tasi', svgIcon: SVG.sliders, run: function () { postAction('setWidgetEditMode', { active: true }); } },
                { id: 'act-dock-reset', badge: 'Dock', title: 'Dock Konum & Boyutunu Sıfırla', sub: 'Dock ölçeğini %100 ve merkeze sıfırla', kw: 'dock sifirla reset konum boyut transform', svgIcon: SVG.sliders, run: function () { postAction('resetDockTransform'); } },
                { id: 'act-self-heal', badge: 'Sistem', title: 'Aurora Kendi Kendini Onar (Self-Heal)', sub: 'İkon önbelleği, kısayollar, görev çubuğu ve kısayol tuşlarını yenile', kw: 'self heal onar yenile ikon onbellek tamir', svgIcon: SVG.bolt, run: function () { postAction('runSelfHeal', { target: 'all' }); } },

                // Productivity & Window Management
                { id: 'prod-focus25', badge: 'Odak', title: '25 Dakika Odak (Pomodoro) Başlat', sub: 'Üst Damla Adada canlı odak sayacı', kw: 'odak 25d pomodoro timer sayac baslat', svgIcon: SVG.timer, run: function () { postAction('setFocusPreset', { minutes: 25, start: true }); } },
                { id: 'prod-focus-reset', badge: 'Odak', title: 'Odak Zamanlayıcıyı Sıfırla', sub: 'Pomodoro sayacını durdur ve sıfırla', kw: 'odak sifirla reset pomodoro', svgIcon: SVG.timer, run: function () { postAction('resetFocus'); } },
                { id: 'prod-awake60', badge: 'Güç', title: 'Uyanık Tut (1 Saat)', sub: 'Awake modu: Ekran ve sistem uyumaz', kw: 'uyanik tut awake caffeine 1 saat', svgIcon: SVG.bolt, run: function () { postAction('setAwakeMode', { mode: '60m' }); } },
                { id: 'prod-awake-off', badge: 'Güç', title: 'Uyanık Tut Modunu Kapat', sub: 'Normal güç planına dön', kw: 'uyanik kapat awake off', svgIcon: SVG.sleep, run: function () { postAction('setAwakeMode', { mode: 'off' }); } },
                { id: 'win-show-desktop', badge: 'Masaüstü', title: 'Masaüstünü Göster (Win+D)', sub: 'Tüm pencereleri simge durumuna küçült', kw: 'masaustu goster show desktop win d', svgIcon: SVG.desktop, run: function () { postAction('showDesktop'); } },
                { id: 'sys-trash', badge: 'Sistem', title: 'Geri Dönüşüm Kutusunu Aç', sub: 'Silinen dosyaları görüntüle', kw: 'geri donusum cop recycle bin trash', svgIcon: SVG.folder, run: function () { postAction('openRecycleBin'); } },
                { id: 'sys-updates', badge: 'Sistem', title: 'Güncellemeleri Kontrol Et', sub: 'GitHub üzerinden yeni Aurora sürümünü denetle', kw: 'guncelleme update github kontrol', svgIcon: SVG.bolt, run: function () { postAction('checkForUpdates'); } }
            ];

            if (Array.isArray(themeList) && themeList.length > 0) {
                cmds.push({
                    id: 'cmd-theme-picker',
                    badge: 'Tema',
                    title: 'Tema Seç / Değiştir',
                    sub: `${themeList.length} küratörlü tema · > Tema <isim>`,
                    kw: 'tema theme renk palet sec',
                    svgIcon: SVG.palette,
                    keepOpen: true,
                    run: function () {
                        query = '> Tema ';
                        selIdx = 0;
                        if (inputEl) {
                            inputEl.value = query;
                            inputEl.focus({ preventScroll: true });
                            inputEl.setSelectionRange(query.length, query.length);
                        }
                        scheduleRender(true);
                    }
                });
            }
            for (let i = 0; i < cmds.length; i++) {
                cmds[i]._meta = prepareSearchMeta(cmds[i].title, cmds[i].sub, cmds[i].kw);
            }
            return cmds;
        }

        function getIndexedQuickCommands(st, themeList) {
            const tc = Array.isArray(themeList) ? themeList.length : 0;
            if (!cachedQuickCmds || cachedQuickCmdsThemeCount !== tc) {
                cachedQuickCmds = buildQuickCommands(st, themeList);
                cachedQuickCmdsThemeCount = tc;
            }
            return cachedQuickCmds;
        }

        function ensureInstalledIndex(installedApps) {
            const len = installedApps.length;
            const firstKey = len > 0 && installedApps[0] ? String(installedApps[0].path || installedApps[0].name || '') : '';
            const lastKey = len > 0 && installedApps[len - 1] ? String(installedApps[len - 1].path || installedApps[len - 1].name || '') : '';
            if (
                installedApps === cachedInstalledRef
                && len === cachedInstalledLen
                && firstKey === cachedInstalledFirst
                && lastKey === cachedInstalledLast
            ) {
                return;
            }
            cachedInstalledRef = installedApps;
            cachedInstalledLen = len;
            cachedInstalledFirst = firstKey;
            cachedInstalledLast = lastKey;

            const nextSettings = [];
            const nextApps = [];
            for (let i = 0; i < len; i++) {
                const a = installedApps[i];
                if (!a) continue;
                if (a.kind === 'setting' || a.kind === 'tool') {
                    nextSettings.push({
                        raw: a,
                        title: a.name || a.path,
                        subtitle: a.category || (a.kind === 'setting' ? 'Windows 11 Ayar Sayfası' : 'Windows Aracı'),
                        path: a.path,
                        kind: a.kind,
                        meta: prepareSearchMeta(a.name || a.path, a.category || '', a.keywords || '')
                    });
                } else {
                    const name = a.name || a.displayName || '';
                    const dedupe = String(a.path || a.aumid || a.key || name).toLowerCase();
                    if (!name || !dedupe) continue;
                    nextApps.push({
                        raw: a,
                        name,
                        badge: a.category || 'Uygulama',
                        subtitle: a.category ? `${a.category} · Başlat` : 'Uygulamayı Başlat',
                        path: a.path || '',
                        aumid: a.aumid || '',
                        key: a.key || '',
                        dedupe,
                        pathLow: a.path ? String(a.path).toLowerCase() : '',
                        aumidLow: a.aumid ? String(a.aumid).toLowerCase() : '',
                        keyLow: a.key ? String(a.key).toLowerCase() : '',
                        isPinned: Boolean(a.isPinned),
                        mono: name.slice(0, 1).toUpperCase(),
                        meta: prepareSearchMeta(name, a.category || '', a.keywords || '')
                    });
                }
            }
            indexedSettingsTools = nextSettings;
            indexedApps = nextApps;
        }

        function getIndexedThemes(themeList) {
            if (themeList === cachedThemesRef && themeList.length === cachedThemesLen) {
                return indexedThemes;
            }
            cachedThemesRef = themeList;
            cachedThemesLen = themeList.length;
            indexedThemes = themeList.map(function (th) {
                const tName = th.name || th.displayName || th.id;
                const tSub = [th.mode || (th.isLight ? 'Açık' : 'Koyu'), th.styleTag || th.visualStyle || '', 'Anında uygula · Enter'].filter(Boolean).join(' · ');
                return {
                    raw: th,
                    tName,
                    tSub,
                    meta: prepareSearchMeta(tName, tSub, `${th.id || ''} ${th.desc || ''}`)
                };
            });
            return indexedThemes;
        }

        function getIndexedProfiles(profiles) {
            if (profiles === cachedProfilesRef && profiles.length === cachedProfilesLen) {
                return indexedProfiles;
            }
            cachedProfilesRef = profiles;
            cachedProfilesLen = profiles.length;
            indexedProfiles = profiles.map(function (pr) {
                return {
                    raw: pr,
                    meta: prepareSearchMeta(pr.name || pr.id, pr.description || '', pr.id || '')
                };
            });
            return indexedProfiles;
        }

        function collectResults() {
            const { normTr, resolveItemIcon } = getCommon();
            const st = getState() || {};
            const cat = getCatalog() || {};
            const iconCache = getIconCache();
            const raw = query || '';
            const trimmed = raw.trim();
            const nq = normTr(trimmed);
            const tokens = nq ? nq.split(/\s+/).filter(Boolean) : [];
            const cmdMode = trimmed.startsWith('>');
            const cmdTerm = cmdMode ? normTr(trimmed.slice(1).trim()) : nq;
            const cmdTokens = cmdMode ? (cmdTerm ? cmdTerm.split(/\s+/).filter(Boolean) : []) : tokens;
            const frecency = getFrecencyMap(st, cat);
            const themeList = getThemesList(st, cat);
            const installedApps = getInstalledAppsList(st, cat);
            ensureInstalledIndex(installedApps);

            const smart = (filter === 'all' && !cmdMode) ? buildSmartCard(trimmed, st) : null;
            const listItems = [];
            let appCards = [];

            // 1. Command Mode (`> ...`) or `commands` tab or matching commands in `all`
            if (cmdMode || filter === 'commands' || (nq.length >= 2 && filter === 'all')) {
                const quickCmds = getIndexedQuickCommands(st, themeList);
                for (const c of quickCmds) {
                    const sc = cmdMode
                        ? (cmdTerm ? scorePrepared(c._meta, cmdTerm, cmdTokens, 0) : 90)
                        : (filter === 'commands' && !nq ? 90 : scorePrepared(c._meta, nq, tokens, 0));
                    if (sc > 0) {
                        listItems.push({
                            kind: 'cmd',
                            id: c.id,
                            score: sc + (cmdMode ? 60 : 0),
                            badge: c.badge,
                            title: c.title,
                            subtitle: c.sub,
                            svgIcon: c.svgIcon,
                            needsArm: Boolean(c.needsArm),
                            keepOpen: Boolean(c.keepOpen),
                            run: c.run
                        });
                    }
                }

                // Dynamic curated themes via `> Tema <q>` (or `tema` search)
                const wantsThemes = cmdMode
                    ? (cmdTerm === '' || cmdTerm.startsWith('tema') || cmdTerm.startsWith('theme'))
                    : (filter === 'commands' && (nq.includes('tema') || nq.includes('theme')));
                if (wantsThemes && themeList.length > 0) {
                    const tq = cmdTerm.replace(/^(tema|theme)\s*/, '').trim();
                    const tTokens = tq ? tq.split(/\s+/).filter(Boolean) : [];
                    const idxThemes = getIndexedThemes(themeList);
                    for (const entry of idxThemes) {
                        const th = entry.raw;
                        const tsc = tq ? scorePrepared(entry.meta, tq, tTokens, 0) : 72;
                        if (tsc > 0) {
                            listItems.push({
                                kind: 'theme',
                                score: tsc + 55,
                                badge: th.mode || (th.isLight ? 'Açık' : 'Koyu'),
                                swatch: th.accent || th.colors?.accentPrimary || '',
                                title: `Tema: ${entry.tName}`,
                                subtitle: entry.tSub,
                                svgIcon: SVG.palette,
                                run: function () { postAction('applyTheme', { id: th.id }); }
                            });
                        }
                    }
                }

                // Dynamic profiles via `> Profil <q>`
                const profiles = Array.isArray(st.profiles) ? st.profiles : [];
                const wantsProfiles = cmdMode && profiles.length > 0 && (cmdTerm === '' || cmdTerm.startsWith('profil') || cmdTerm.startsWith('profile'));
                if (wantsProfiles) {
                    const pq = cmdTerm.replace(/^(profil|profile)\s*/, '').trim();
                    const pTokens = pq ? pq.split(/\s+/).filter(Boolean) : [];
                    const idxProfiles = getIndexedProfiles(profiles);
                    for (const entry of idxProfiles) {
                        const pr = entry.raw;
                        const psc = pq ? scorePrepared(entry.meta, pq, pTokens, 0) : 68;
                        if (psc > 0) {
                            const isActive = pr.id === st.activeProfileId || pr.active;
                            listItems.push({
                                kind: 'cmd',
                                score: psc + 52,
                                badge: isActive ? 'Aktif' : 'Profil',
                                title: `Profil: ${pr.name || pr.id}`,
                                subtitle: isActive ? 'Şu anda aktif çalışma profili' : 'Çalışma profiline geç · Enter',
                                svgIcon: SVG.layers,
                                run: function () { postAction('switchProfile', { id: pr.id }); }
                            });
                        }
                    }
                }

                // Built-in Windows Settings & System Tools from indexed installedApps
                if (!cmdMode || cmdTerm.length >= 2) {
                    const termForSettings = cmdMode ? cmdTerm : nq;
                    const termTokens = cmdMode ? cmdTokens : tokens;
                    for (const entry of indexedSettingsTools) {
                        const frec = Number(frecency[entry.path] || 0);
                        const sc = termForSettings
                            ? scorePrepared(entry.meta, termForSettings, termTokens, frec)
                            : (filter === 'commands' ? 60 + frec * 6 : 0);
                        if (sc > 0) {
                            const p = entry.path;
                            listItems.push({
                                kind: 'setting',
                                score: sc + 20,
                                badge: entry.kind === 'setting' ? 'Windows Ayarı' : 'Sistem Aracı',
                                title: entry.title,
                                subtitle: entry.subtitle,
                                _iconSource: entry.raw,
                                svgIcon: entry.kind === 'setting' ? SVG.settings : SVG.sliders,
                                path: p,
                                run: function () {
                                    bumpFrecency(p);
                                    postAction('launchPath', { path: p });
                                }
                            });
                        }
                    }
                }

                // Live shell command execution (`> ipconfig`, `> ping 8.8.8.8`) via `runOmniCommand`
                if (cmdMode) {
                    const shellCmd = trimmed.slice(1).trim();
                    if (shellCmd.length >= 2) {
                        listItems.push({
                            kind: 'shell',
                            score: 260,
                            badge: 'PowerShell',
                            title: `Komutu Çalıştır: ${shellCmd}`,
                            subtitle: 'runOmniCommand ile güvenli terminal yürütme · Enter',
                            svgIcon: SVG.terminal,
                            run: function () { postAction('runOmniCommand', { cmd: shellCmd }); }
                        });
                    }
                    listItems.sort(function (a, b) { return b.score - a.score; });
                    const topCmds = listItems.slice(0, 14);
                    for (const it of topCmds) {
                        if (it._iconSource) {
                            it.icon = resolveItemIcon(iconCache, it._iconSource);
                            delete it._iconSource;
                        }
                    }
                    return { smart: null, listItems: topCmds, appCards: [] };
                }
            }

            // 2. Running Windows (with Close button)
            if (filter === 'all' || filter === 'windows') {
                const winSeen = new Set();
                const rawWins = (Array.isArray(st.openWindows) && st.openWindows.length > 0)
                    ? st.openWindows
                    : (Array.isArray(st.groups) ? st.groups.flatMap(function (g) {
                        return (g.windows || []).map(function (w) {
                            return {
                                hwnd: w.hwnd,
                                title: w.title,
                                processName: w.processName || g.displayName,
                                displayName: g.displayName,
                                isActive: w.isActive,
                                iconKey: g.iconKey || w.iconKey,
                                icon: w.icon || g.icon
                            };
                        });
                    }) : []);

                for (const w of rawWins) {
                    if (!w || !w.hwnd || winSeen.has(w.hwnd)) continue;
                    winSeen.add(w.hwnd);
                    const appName = w.displayName || w.processName || 'Pencere';
                    const cleanT = cleanWindowTitle(w.title || appName, appName);
                    const sc = nq
                        ? scoreMatch(`${appName} ${cleanT}`, w.title || '', 'acik pencere', nq, tokens, 1)
                        : (filter === 'windows' ? (w.isActive ? 900 : 750) : 0);
                    if (sc > 0) {
                        listItems.push({
                            kind: 'win',
                            score: sc + (nq ? 60 : 0),
                            badge: w.isActive ? 'Aktif Pencere' : 'Pencere',
                            hwnd: w.hwnd,
                            title: cleanT,
                            subtitle: `${appName} · Öne Getir`,
                            _iconSource: w,
                            svgIcon: SVG.desktop,
                            mono: appName.slice(0, 1).toUpperCase(),
                            run: function () { postAction('focusWindow', { hwnd: w.hwnd }); }
                        });
                    }
                }
            }

            // 3. Local Files & Folders (exact query or live prefix-filtered cached hits to avoid flashing)
            if ((filter === 'all' || filter === 'files') && Array.isArray(latestFileHits) && latestFileHits.length > 0 && latestFileHitsQuery) {
                const exactHit = latestFileHitsQuery === trimmed;
                const normHitQ = exactHit ? '' : normTr(latestFileHitsQuery);
                const canPrefixFilter = exactHit || (nq && normHitQ && nq.startsWith(normHitQ));
                if (canPrefixFilter) {
                    let addedFiles = 0;
                    for (const fh of latestFileHits) {
                        if (addedFiles >= 12) break;
                        const p = fh.path || fh.fullPath || '';
                        if (!p) continue;
                        const name = fh.name || fh.title || p.split(/[\\/]/).pop() || p;
                        const frec = Number(frecency[p] || 0);
                        let fScore = (Number(fh.score) || 400) + Math.min(200, frec * 30);
                        if (!exactHit) {
                            const normName = normTr(name);
                            if (!tokens.every(function (t) { return normName.includes(t); })) continue;
                            fScore = normName.startsWith(nq) ? Math.max(fScore, 520 + Math.min(200, frec * 30)) : fScore;
                        }
                        addedFiles++;
                        listItems.push({
                            kind: 'file',
                            score: fScore,
                            badge: fh.badge || (fh.isDir ? 'Klasör' : 'Dosya'),
                            path: p,
                            title: name,
                            subtitle: fh.subtitle || p,
                            _iconSource: fh,
                            svgIcon: fh.isDir ? SVG.folder : SVG.file,
                            run: function () {
                                bumpFrecency(p);
                                postAction('launchPath', { path: p });
                            }
                        });
                    }
                }
            }

            // 4. Clipboard & System Tray matches (when searching in `all`)
            if (filter === 'all' && nq.length >= 2) {
                for (const c of (st.clipboard || []).slice(0, 12)) {
                    const text = String(c.preview || c.text || '').trim();
                    if (!text) continue;
                    const sc = scoreMatch(text, c.sourceApp || '', 'pano clipboard', nq, tokens, c.pinned ? 2 : 0);
                    if (sc > 0) {
                        listItems.push({
                            kind: 'clip',
                            score: sc + (c.pinned ? 40 : 0),
                            badge: c.pinned ? 'Pano ★' : 'Pano',
                            clipId: c.id,
                            title: text.slice(0, 76),
                            subtitle: `${c.sourceApp || 'Pano'} · ${c.time || ''} · Enter: Kopyala`,
                            icon: c.thumb || null,
                            svgIcon: SVG.clip,
                            run: function () { postAction('copyClipById', { id: c.id }); }
                        });
                    }
                }
                for (const tr of (st.trayApps || [])) {
                    const sc = scoreMatch(tr.name || '', tr.subtitle || '', 'tepsi arka plan', nq, tokens, 0);
                    if (sc > 0) {
                        listItems.push({
                            kind: 'tray',
                            score: sc + 15,
                            badge: 'Sistem Tepsisi',
                            title: tr.name || tr.key,
                            subtitle: tr.subtitle || `${tr.memoryMb || 0} MB arka plan`,
                            _iconSource: tr,
                            svgIcon: SVG.layers,
                            run: function () { postAction('openTrayAppByKey', { key: tr.key }); }
                        });
                    }
                }
            }

            // 5. Installed & Dock Applications
            if (filter === 'all' || filter === 'apps') {
                const seenApps = new Set();
                const pinnedSet = new Set();
                for (const g of (Array.isArray(st.groups) ? st.groups : [])) {
                    if (!g || !g.isPinned) continue;
                    for (const k of [g.executablePath, g.aumid, g.key]) {
                        if (k) pinnedSet.add(String(k).toLowerCase());
                    }
                }
                for (const p of (Array.isArray(st.pinnedShortcuts) ? st.pinnedShortcuts : [])) {
                    if (!p) continue;
                    const rawPath = String(p.path || '').toLowerCase();
                    if (rawPath) {
                        pinnedSet.add(rawPath);
                        if (rawPath.startsWith('appsfolder:')) pinnedSet.add(rawPath.slice('appsfolder:'.length));
                    }
                    if (p.iconKey) pinnedSet.add(String(p.iconKey).toLowerCase());
                }

                const scoredApps = [];
                function evalAppCandidate(entry, isExtra) {
                    const dedupe = entry.dedupe;
                    if (!entry.name || !dedupe || seenApps.has(dedupe)) return;
                    seenApps.add(dedupe);

                    const frec = Number(frecency[entry.path] || 0);
                    const isPinned = Boolean(
                        entry.isPinned
                        || pinnedSet.has(dedupe)
                        || (entry.pathLow && pinnedSet.has(entry.pathLow))
                        || (entry.aumidLow && pinnedSet.has(entry.aumidLow))
                        || (entry.keyLow && pinnedSet.has(entry.keyLow))
                    );
                    const sc = nq
                        ? (isExtra
                            ? scoreMatch(entry.name, '', '', nq, tokens, frec)
                            : scorePrepared(entry.meta, nq, tokens, frec))
                        : (500 + (isPinned ? 60 : 0) + Math.min(280, frec * 35));
                    if (sc <= 0) return;

                    const pathVal = entry.path;
                    const keyVal = entry.key;
                    scoredApps.push({
                        kind: 'app',
                        score: sc + (isPinned ? 12 : 0),
                        badge: entry.badge,
                        name: entry.name,
                        title: entry.name,
                        subtitle: entry.subtitle,
                        path: pathVal,
                        aumid: entry.aumid,
                        key: keyVal,
                        isPinned,
                        _iconSource: entry.raw,
                        mono: entry.mono,
                        run: function () {
                            if (pathVal) {
                                bumpFrecency(pathVal);
                                postAction('launchPath', { path: pathVal });
                            } else if (keyVal) {
                                postAction('launchNewInstance', { key: keyVal });
                            }
                        }
                    });
                }

                for (let i = 0; i < indexedApps.length; i++) {
                    evalAppCandidate(indexedApps[i], false);
                }
                for (const g of (Array.isArray(st.groups) ? st.groups : [])) {
                    if (!g || !g.displayName) continue;
                    const path = g.executablePath || '';
                    const aumid = g.aumid || '';
                    const key = g.key || '';
                    const dedupe = String(path || aumid || key || g.displayName).toLowerCase();
                    evalAppCandidate({
                        raw: g,
                        name: g.displayName,
                        badge: 'Uygulama',
                        subtitle: 'Uygulamayı Başlat',
                        path,
                        aumid,
                        key,
                        dedupe,
                        pathLow: path.toLowerCase(),
                        aumidLow: aumid.toLowerCase(),
                        keyLow: key.toLowerCase(),
                        isPinned: Boolean(g.isPinned),
                        mono: g.displayName.slice(0, 1).toUpperCase()
                    }, true);
                }
                for (const p of (Array.isArray(st.pinnedShortcuts) ? st.pinnedShortcuts : [])) {
                    if (!p || !p.name) continue;
                    const path = p.path || '';
                    const key = p.iconKey || '';
                    const dedupe = String(path || key || p.name).toLowerCase();
                    evalAppCandidate({
                        raw: p,
                        name: p.name,
                        badge: 'Uygulama',
                        subtitle: 'Uygulamayı Başlat',
                        path,
                        aumid: '',
                        key,
                        dedupe,
                        pathLow: path.toLowerCase(),
                        aumidLow: '',
                        keyLow: key.toLowerCase(),
                        isPinned: true,
                        mono: p.name.slice(0, 1).toUpperCase()
                    }, true);
                }

                scoredApps.sort(function (a, b) { return b.score - a.score; });

                if (!nq) {
                    appCards = scoredApps.slice(0, filter === 'apps' ? 36 : 16);
                    for (const ap of appCards) {
                        if (ap._iconSource) {
                            ap.icon = resolveItemIcon(iconCache, ap._iconSource);
                            delete ap._iconSource;
                        }
                    }
                } else {
                    const topApps = scoredApps.slice(0, filter === 'apps' ? 16 : 8);
                    for (const ap of topApps) listItems.push(ap);
                }
            }

            // 6. Web Search Fallback (when typing a query)
            if (trimmed.length >= 2 && !smart && filter === 'all') {
                listItems.push({
                    kind: 'web',
                    score: 15,
                    badge: 'Google',
                    title: `"${trimmed}" için Google'da Ara`,
                    subtitle: 'Tarayıcıda aç · Kısayol: g <sorgu>',
                    svgIcon: SVG.search,
                    run: function () {
                        postAction('openWebUrl', { url: 'https://www.google.com/search?q=' + encodeURIComponent(trimmed) });
                    }
                });
            }

            listItems.sort(function (a, b) { return b.score - a.score; });
            const topList = listItems.slice(0, 12);
            for (const it of topList) {
                if (it._iconSource) {
                    it.icon = resolveItemIcon(iconCache, it._iconSource);
                    delete it._iconSource;
                }
            }
            return {
                smart,
                listItems: topList,
                appCards
            };
        }

        function renderIconHtml(it) {
            const { escHtml, toImageDataUri } = getCommon();
            const src = it.icon ? toImageDataUri(it.icon, 'image/png') : '';
            if (src) {
                return `<img src="${escHtml(src)}" alt="" />`;
            }
            if (it.svgIcon) {
                return `<span style="width:22px;height:22px;border-radius:var(--r-xs);background:var(--bg-inset);color:var(--accent-1);display:inline-flex;align-items:center;justify-content:center;flex-shrink:0;">${it.svgIcon}</span>`;
            }
            return `<span style="width:22px;height:22px;border-radius:var(--r-xs);background:var(--accent-soft);color:var(--accent-1);font-size:var(--fs-xs);font-weight:800;display:inline-flex;align-items:center;justify-content:center;flex-shrink:0;">${escHtml(it.mono || 'A')}</span>`;
        }

        function renderTabs() {
            if (!tabsEl) return;
            tabsEl.classList.add('omni-filters');
            if (!tabsRendered || tabsEl.children.length === 0) {
                tabsEl.innerHTML = getTabsHtml();
                tabsRendered = true;
                lastRenderedFilter = filter;
                return;
            }
            if (lastRenderedFilter !== filter) {
                lastRenderedFilter = filter;
                const btns = tabsEl.querySelectorAll('[data-omni-filter]');
                for (let i = 0; i < btns.length; i++) {
                    const b = btns[i];
                    b.classList.toggle('active', b.getAttribute('data-omni-filter') === filter);
                }
            }
        }

        function renderFooter() {
            if (!footerEl || footerRendered) return;
            footerEl.classList.add('omni-foot');
            footerEl.innerHTML = getFooterHtml();
            footerRendered = true;
        }

        function buildRenderSignature(smart, listItems, appCards, emptyTip) {
            const parts = [filter, armedPowerId, emptyTip];
            if (smart) {
                parts.push('S', smart.badge || '', smart.title || '', smart.subtitle || '', smart.swatch || '', smart.copyText || '');
            }
            for (let i = 0; i < listItems.length; i++) {
                const it = listItems[i];
                parts.push(
                    it.kind || '',
                    it.id || '',
                    it.badge || '',
                    it.title || '',
                    it.subtitle || '',
                    it.isPinned ? '1' : '0',
                    it.hwnd || '',
                    it.path || '',
                    it.icon ? '1' : '0'
                );
            }
            for (let i = 0; i < appCards.length; i++) {
                const ap = appCards[i];
                parts.push(
                    ap.name || '',
                    ap.path || '',
                    ap.isPinned ? '1' : '0',
                    ap.icon ? '1' : '0'
                );
            }
            return parts.join('\u0001');
        }

        function computeRefreshSignature() {
            const st = getState() || {};
            const cat = getCatalog() || {};
            const apps = getInstalledAppsList(st, cat);
            const themes = getThemesList(st, cat);
            const frec = getFrecencyMap(st, cat);
            const frecKeys = frec ? Object.keys(frec) : [];
            let frecSum = 0;
            for (let i = 0; i < frecKeys.length; i++) {
                frecSum += Number(frec[frecKeys[i]] || 0);
            }
            const wins = Array.isArray(st.openWindows) ? st.openWindows : [];
            const groups = Array.isArray(st.groups) ? st.groups : [];
            const pinned = Array.isArray(st.pinnedShortcuts) ? st.pinnedShortcuts : [];
            const clips = Array.isArray(st.clipboard) ? st.clipboard : [];
            const trays = Array.isArray(st.trayApps) ? st.trayApps : [];
            const profiles = Array.isArray(st.profiles) ? st.profiles : [];
            const mk = st.market || {};

            const parts = [
                'A', apps.length,
                apps.length > 0 && apps[0] ? (apps[0].id || apps[0].path || '') : '',
                apps.length > 0 && apps[apps.length - 1] ? (apps[apps.length - 1].id || apps[apps.length - 1].path || '') : '',
                'T', themes.length,
                'F', frecKeys.length, frecSum,
                'P', st.activeProfileId || '', profiles.length,
                'M', mk.valid ? 1 : 0, mk.usdTry || 0, mk.eurTry || 0, mk.gbpTry || 0, mk.btcUsd || 0
            ];
            for (let i = 0; i < wins.length; i++) {
                const w = wins[i];
                if (w) parts.push('W', w.hwnd || 0, w.title || '', w.isActive ? 1 : 0);
            }
            for (let i = 0; i < groups.length; i++) {
                const g = groups[i];
                if (g) parts.push('G', g.key || '', g.isPinned ? 1 : 0, g.windows ? g.windows.length : 0, g.displayName || '', g.icon ? 1 : 0);
            }
            for (let i = 0; i < pinned.length; i++) {
                const p = pinned[i];
                if (p) parts.push('S', p.name || '', p.path || '', p.icon ? 1 : 0);
            }
            const clipLim = Math.min(12, clips.length);
            for (let i = 0; i < clipLim; i++) {
                const c = clips[i];
                if (c) parts.push('C', c.id || 0, c.pinned ? 1 : 0);
            }
            for (let i = 0; i < trays.length; i++) {
                const t = trays[i];
                if (t) parts.push('R', t.key || '', t.name || '');
            }
            return parts.join('\u0001');
        }

        function scheduleRender(resetScroll) {
            if (!open) return;
            if (resetScroll) pendingResetScroll = true;
            if (renderRafId !== null) return;
            const raf = typeof requestAnimationFrame === 'function'
                ? requestAnimationFrame
                : function (fn) { return setTimeout(fn, 0); };
            renderRafId = raf(function () {
                renderRafId = null;
                const shouldReset = pendingResetScroll;
                pendingResetScroll = false;
                if (open) renderNow(shouldReset);
            });
        }

        function renderNow(resetScroll) {
            if (!open) return;
            ensureScaffold();
            const { escHtml, safeCssColor } = getCommon();

            if (clearBtnEl) {
                const wantDisplay = query ? 'inline-flex' : 'none';
                if (clearBtnEl.style.display !== wantDisplay) {
                    clearBtnEl.style.display = wantDisplay;
                }
            }
            renderTabs();
            renderFooter();

            if (!listEl) return;
            const { smart, listItems, appCards } = collectResults();
            hasAppGrid = appCards.length > 0;

            const emptyTip = (!smart && listItems.length === 0 && appCards.length === 0)
                ? (query.trim() || 'sorgu')
                : '';
            const nextSig = buildRenderSignature(smart, listItems, appCards, emptyTip);
            if (nextSig === lastRenderSig) {
                if (selIdx >= currentItems.length) {
                    selIdx = Math.max(0, currentItems.length - 1);
                }
                syncSelectionVisual(false);
                return;
            }
            lastRenderSig = nextSig;

            const prevScrollTop = resetScroll ? 0 : (listEl.scrollTop || 0);
            currentItems = [];
            let html = '';

            if (smart) {
                const idx = currentItems.length;
                currentItems.push(smart);
                const selCls = selIdx === idx ? ' sel' : '';
                const swatch = smart.swatch ? safeCssColor(smart.swatch) : '';
                html += `
                    <div class="omni-smart-card${selCls}" data-omni-idx="${idx}">
                        <div style="display:flex;align-items:center;gap:10px;min-width:0;">
                            ${swatch
                                ? `<span class="omni-swatch" style="background:${escHtml(swatch)};"></span>`
                                : `<span style="padding:3px 8px;border-radius:var(--r-xs);background:var(--accent-soft);color:var(--accent-1);font-size:var(--fs-xs);font-weight:800;flex-shrink:0;">${escHtml(smart.badge)}</span>`}
                            <div style="min-width:0;">
                                <div class="num" style="font-size:var(--fs-md);font-weight:800;color:var(--text-1);white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${escHtml(smart.title)}</div>
                                <div style="font-size:var(--fs-xs);color:var(--text-2);white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${escHtml(smart.subtitle)}</div>
                            </div>
                        </div>
                        <div class="omni-row-acts">
                            ${smart.copyText ? `<button type="button" class="omni-act-btn" data-omni-act="copy" data-omni-idx="${idx}" title="Sonucu Kopyala">${SVG.copy}<span>Kopyala</span></button>` : ''}
                            <span class="omni-kbd">Enter</span>
                        </div>
                    </div>
                `;
            }

            if (listItems.length > 0) {
                html += `<div class="omni-list">`;
                for (const it of listItems) {
                    const idx = currentItems.length;
                    currentItems.push(it);
                    const selCls = selIdx === idx ? ' sel' : '';
                    const isArmed = Boolean(it.needsArm && armedPowerId === it.id);
                    const swatch = it.swatch ? safeCssColor(it.swatch) : '';
                    const iconHtml = swatch
                        ? `<span class="omni-swatch" style="width:22px;height:22px;background:${escHtml(swatch)};"></span>`
                        : renderIconHtml(it);

                    let rowActs = '';
                    if (it.kind === 'file' && it.path) {
                        rowActs = `<button type="button" class="omni-act-btn" data-omni-act="reveal" data-omni-idx="${idx}" title="Klasörde Göster">${SVG.folder}<span>Göster</span></button>`;
                    } else if (it.kind === 'win' && it.hwnd) {
                        rowActs = `<button type="button" class="omni-act-btn danger" data-omni-act="closeWin" data-omni-idx="${idx}" title="Pencereyi Kapat">${SVG.close}<span>Kapat</span></button>`;
                    } else if (it.kind === 'app' && (it.path || it.name)) {
                        rowActs = `<button type="button" class="omni-act-btn" data-omni-act="pin" data-omni-idx="${idx}" title="${it.isPinned ? 'Dock\'tan Kaldır' : 'Dock\'a Sabitle'}">${SVG.pin}</button>`;
                    } else if (it.kind === 'clip') {
                        rowActs = `<button type="button" class="omni-act-btn" data-omni-act="copy" data-omni-idx="${idx}" title="Panoya Kopyala">${SVG.copy}<span>Kopyala</span></button>`;
                    }

                    const subText = isArmed ? 'Onaylamak için tekrar tıklayın veya Enter\'a basın!' : (it.subtitle || '');
                    const armBadge = isArmed ? '<span class="omni-act-btn danger armed">Onayla</span>' : `<span class="omni-kbd">${escHtml(it.badge || 'Sonuç')}</span>`;

                    html += `
                        <div class="omni-row${selCls}" data-omni-idx="${idx}">
                            ${iconHtml}
                            <div style="flex:1;min-width:0;">
                                <div style="font-size:var(--fs-base);font-weight:700;color:var(--text-1);white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${escHtml(it.title)}</div>
                                <div style="font-size:var(--fs-xs);color:${isArmed ? 'var(--state-danger)' : 'var(--text-2)'};white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${escHtml(subText)}</div>
                            </div>
                            <div class="omni-row-acts">
                                ${rowActs}
                                ${armBadge}
                            </div>
                        </div>
                    `;
                }
                html += `</div>`;
            }

            if (appCards.length > 0) {
                const gridStart = currentItems.length;
                html += `<div class="omni-grid-lbl"><span>Uygulamalar (${appCards.length})</span><span>Sabitlemek için üzerine gelin</span></div>`;
                html += `<div class="omni-grid" data-grid-start="${gridStart}">`;
                for (const ap of appCards) {
                    const idx = currentItems.length;
                    currentItems.push(ap);
                    const selCls = selIdx === idx ? ' sel' : '';
                    const pinCls = ap.isPinned ? ' pinned' : '';
                    html += `
                        <div class="omni-app-card${selCls}" data-omni-idx="${idx}">
                            ${renderIconHtml(ap)}
                            <span style="flex:1;min-width:0;font-size:var(--fs-sm);font-weight:600;color:var(--text-1);white-space:nowrap;overflow:hidden;text-overflow:ellipsis;" title="${escHtml(ap.name)}">${escHtml(ap.name)}</span>
                            <button type="button" class="pin-mini${pinCls}" data-omni-act="pin" data-omni-idx="${idx}" title="${ap.isPinned ? 'Dock\'tan Kaldır' : 'Dock\'a Sabitle'}">${SVG.pin}</button>
                        </div>
                    `;
                }
                html += `</div>`;
            }

            if (currentItems.length === 0) {
                html = `<div class="omni-empty">Eşleşen sonuç yok · Web araması için <span class="omni-kbd">g ${escHtml(emptyTip)}</span></div>`;
            }

            if (selIdx >= currentItems.length) {
                selIdx = Math.max(0, currentItems.length - 1);
            }
            activeSelEl = null;
            listEl.innerHTML = html;
            listEl.scrollTop = prevScrollTop;
            syncSelectionVisual(false);
        }

        function syncSelectionVisual(scrollIntoView) {
            if (!listEl) return;
            if (activeSelEl && activeSelEl.isConnected) {
                activeSelEl.classList.remove('sel');
            }
            const nextEl = currentItems.length > 0
                ? listEl.querySelector(
                    '.omni-smart-card[data-omni-idx="' + selIdx + '"], ' +
                    '.omni-row[data-omni-idx="' + selIdx + '"], ' +
                    '.omni-app-card[data-omni-idx="' + selIdx + '"]'
                )
                : null;
            if (nextEl) {
                nextEl.classList.add('sel');
            }
            activeSelEl = nextEl || null;

            if (scrollIntoView === true && activeSelEl) {
                const relTop = activeSelEl.offsetParent === listEl
                    ? activeSelEl.offsetTop
                    : Math.max(0, activeSelEl.offsetTop - listEl.offsetTop);
                const elH = activeSelEl.offsetHeight || 0;
                const viewTop = listEl.scrollTop || 0;
                const viewH = listEl.clientHeight || 0;
                if (viewH > 0) {
                    if (relTop < viewTop) {
                        listEl.scrollTop = relTop;
                    } else if (relTop + elH > viewTop + viewH) {
                        listEl.scrollTop = Math.max(0, relTop + elH - viewH);
                    }
                }
            }
        }

        function scheduleLocalFileSearch(rawQ) {
            if (fileSearchTimer) {
                clearTimeout(fileSearchTimer);
                fileSearchTimer = null;
            }
            const trimmed = String(rawQ || '').trim();
            const allowFiles = (filter === 'all' || filter === 'files')
                && trimmed.length >= 2
                && !trimmed.startsWith('>')
                && !/^(g|yt|gh)\s+/i.test(trimmed);
            if (!allowFiles) {
                latestFileHits = [];
                latestFileHitsQuery = '';
                pendingFileQuery = '';
                return;
            }
            if (trimmed === latestFileHitsQuery || trimmed === pendingFileQuery) return;
            const seq = ++fileSearchSeq;
            pendingFileQuery = trimmed;
            fileSearchTimer = setTimeout(function () {
                fileSearchTimer = null;
                postAction('searchLocalFiles', { query: trimmed, seq });
            }, 150);
        }

        function executeItem(idx) {
            const it = currentItems[idx];
            if (!it) return;

            if (it.needsArm && armedPowerId !== it.id) {
                armedPowerId = it.id;
                clearTimeout(armedPowerTimer);
                armedPowerTimer = setTimeout(function () {
                    armedPowerId = '';
                    if (open) scheduleRender(false);
                }, 4000);
                renderNow(false);
                return;
            }
            armedPowerId = '';
            clearTimeout(armedPowerTimer);

            if (it.kind === 'smart' && it.copyText) {
                postAction('copyText', { text: it.copyText });
                close();
                return;
            }
            if ((it.kind === 'smart-web' || it.kind === 'web') && it.url) {
                postAction('openWebUrl', { url: it.url });
                close();
                return;
            }
            if (typeof it.run === 'function') {
                it.run();
                if (!it.keepOpen) close();
            }
        }

        function handleQuickAction(act, idx) {
            const it = currentItems[idx];
            if (!it) return;
            if (act === 'reveal' && it.path) {
                postAction('revealPath', { path: it.path });
                close();
            } else if (act === 'closeWin' && it.hwnd) {
                postAction('closeWindow', { hwnd: it.hwnd });
                const st = getState();
                if (st && Array.isArray(st.openWindows)) {
                    st.openWindows = st.openWindows.filter(function (w) { return w.hwnd !== it.hwnd; });
                }
                lastRefreshSig = '';
                renderNow(false);
            } else if (act === 'pin') {
                postAction('togglePin', {
                    name: it.name || it.title || '',
                    path: it.path || '',
                    aumid: it.aumid || ''
                });
            } else if (act === 'copy') {
                if (it.copyText) {
                    postAction('copyText', { text: it.copyText });
                    close();
                } else if (it.clipId !== undefined) {
                    postAction('copyClipById', { id: it.clipId });
                    close();
                }
            }
        }

        function setFilter(nextFilter) {
            filter = normalizeFilterId(nextFilter);
            selIdx = 0;
            if (open) {
                scheduleLocalFileSearch(query);
                renderNow(true);
                if (inputEl && document.activeElement !== inputEl) {
                    inputEl.focus({ preventScroll: true });
                }
            }
        }

        function setQuery(val) {
            query = String(val || '');
            selIdx = 0;
            armedPowerId = '';
            if (inputEl && inputEl.value !== query) inputEl.value = query;
            if (clearBtnEl) {
                const wantDisplay = query ? 'inline-flex' : 'none';
                if (clearBtnEl.style.display !== wantDisplay) {
                    clearBtnEl.style.display = wantDisplay;
                }
            }
            scheduleLocalFileSearch(query);
            if (open) scheduleRender(true);
        }

        function handleKeydown(e) {
            if (!open || !e) return false;
            if (e.isComposing || e.keyCode === 229) return false;
            const total = currentItems.length;
            if (e.key === 'Escape') {
                e.preventDefault();
                e.stopPropagation();
                close();
                return true;
            }
            if (e.key === 'Tab') {
                e.preventDefault();
                e.stopPropagation();
                const ids = OMNI_TABS.map(function (t) { return t.id; });
                const cur = ids.indexOf(filter);
                const next = ids[(cur + (e.shiftKey ? ids.length - 1 : 1)) % ids.length];
                setFilter(next);
                return true;
            }
            if (e.key === 'ArrowDown' && total > 0) {
                e.preventDefault();
                suppressHoverUntil = (typeof performance !== 'undefined' ? performance.now() : Date.now()) + 200;
                selIdx = (selIdx + 1) % total;
                syncSelectionVisual(true);
                return true;
            }
            if (e.key === 'ArrowUp' && total > 0) {
                e.preventDefault();
                suppressHoverUntil = (typeof performance !== 'undefined' ? performance.now() : Date.now()) + 200;
                selIdx = (selIdx - 1 + total) % total;
                syncSelectionVisual(true);
                return true;
            }
            if ((e.key === 'ArrowRight' || e.key === 'ArrowLeft') && total > 0) {
                if (!hasAppGrid || query.trim() || e.shiftKey || e.ctrlKey || e.altKey || e.metaKey) {
                    return false;
                }
                e.preventDefault();
                suppressHoverUntil = (typeof performance !== 'undefined' ? performance.now() : Date.now()) + 200;
                selIdx = e.key === 'ArrowRight'
                    ? (selIdx + 1) % total
                    : (selIdx - 1 + total) % total;
                syncSelectionVisual(true);
                return true;
            }
            if (e.key === 'Enter' && total > 0) {
                e.preventDefault();
                executeItem(selIdx);
                return true;
            }
            return false;
        }

        function bindEvents() {
            ensureScaffold();
            if (containerEl && !containerEl.dataset.omniBound) {
                containerEl.dataset.omniBound = '1';
                containerEl.addEventListener('mousedown', function (e) {
                    if (e.target.closest('[data-omni-filter], [data-omni-clear], [data-omni-act]')) {
                        e.preventDefault();
                    }
                });
                containerEl.addEventListener('click', function (e) {
                    const tabBtn = e.target.closest('[data-omni-filter]');
                    if (tabBtn) {
                        e.stopPropagation();
                        setFilter(tabBtn.getAttribute('data-omni-filter'));
                        return;
                    }
                    if (e.target.closest('[data-omni-clear]')) {
                        e.stopPropagation();
                        setQuery('');
                        if (inputEl && document.activeElement !== inputEl) {
                            inputEl.focus({ preventScroll: true });
                        }
                        return;
                    }
                    const actBtn = e.target.closest('[data-omni-act]');
                    if (actBtn) {
                        e.stopPropagation();
                        handleQuickAction(actBtn.getAttribute('data-omni-act'), Number(actBtn.getAttribute('data-omni-idx')));
                        return;
                    }
                    const row = e.target.closest('[data-omni-idx]');
                    if (row) {
                        executeItem(Number(row.getAttribute('data-omni-idx')));
                    }
                });

                containerEl.addEventListener('mousemove', function (e) {
                    const now = typeof performance !== 'undefined' ? performance.now() : Date.now();
                    if (now < suppressHoverUntil) return;
                    if (Math.abs(e.clientX - lastPointerX) < 2 && Math.abs(e.clientY - lastPointerY) < 2) return;
                    lastPointerX = e.clientX;
                    lastPointerY = e.clientY;
                    const row = e.target.closest('[data-omni-idx]');
                    if (!row || row.tagName === 'BUTTON') return;
                    const idx = Number(row.getAttribute('data-omni-idx'));
                    if (Number.isFinite(idx) && idx !== selIdx) {
                        selIdx = idx;
                        syncSelectionVisual(false);
                    }
                });

                containerEl.addEventListener('keydown', handleKeydown);
            }

            if (inputEl && !inputEl.dataset.omniInputBound) {
                inputEl.dataset.omniInputBound = '1';
                inputEl.addEventListener('compositionstart', function () {
                    isComposing = true;
                });
                inputEl.addEventListener('compositionend', function () {
                    isComposing = false;
                    setQuery(inputEl.value);
                });
                inputEl.addEventListener('input', function () {
                    if (isComposing) return;
                    setQuery(inputEl.value);
                });
                inputEl.addEventListener('focus', function () {
                    if (typeof cfg.onFocusInput === 'function') cfg.onFocusInput();
                });
            }
        }

        function openController(initialQuery) {
            bindEvents();
            if (renderRafId !== null && typeof cancelAnimationFrame === 'function') {
                cancelAnimationFrame(renderRafId);
                renderRafId = null;
            }
            pendingResetScroll = false;
            open = true;
            filter = 'all';
            selIdx = 0;
            armedPowerId = '';
            isComposing = false;
            latestFileHits = [];
            latestFileHitsQuery = '';
            pendingFileQuery = '';
            lastRenderSig = '';
            lastRefreshSig = '';
            activeSelEl = null;
            query = typeof initialQuery === 'string' ? initialQuery : '';

            if (containerEl) containerEl.classList.add('open');
            if (inputEl) inputEl.value = query;
            if (typeof cfg.onFocusInput === 'function') cfg.onFocusInput();

            renderNow(true);
            lastRefreshSig = computeRefreshSignature();
            const raf = typeof requestAnimationFrame === 'function'
                ? requestAnimationFrame
                : function (fn) { return setTimeout(fn, 0); };
            raf(function () {
                if (!open) return;
                if (inputEl) {
                    inputEl.focus({ preventScroll: true });
                    inputEl.setSelectionRange(inputEl.value.length, inputEl.value.length);
                }
                if (typeof cfg.onReportHitRects === 'function') cfg.onReportHitRects();
            });
        }

        function close(opts) {
            const silent = Boolean(opts && opts.silent);
            if (!open && silent) return;
            if (!open && !containerEl?.classList?.contains('open')) return;
            open = false;
            armedPowerId = '';
            isComposing = false;
            pendingResetScroll = false;
            lastRenderSig = '';
            lastRefreshSig = '';
            activeSelEl = null;
            clearTimeout(armedPowerTimer);
            if (renderRafId !== null && typeof cancelAnimationFrame === 'function') {
                cancelAnimationFrame(renderRafId);
                renderRafId = null;
            }
            if (fileSearchTimer) {
                clearTimeout(fileSearchTimer);
                fileSearchTimer = null;
            }
            if (containerEl) containerEl.classList.remove('open');
            if (!silent) {
                if (typeof cfg.close === 'function') cfg.close();
                if (typeof cfg.onReportHitRects === 'function') cfg.onReportHitRects();
            }
        }

        function onFileSearchResults(msg) {
            if (!open || !msg || !Array.isArray(msg.files)) return;
            if (typeof msg.seq === 'number' && msg.seq !== fileSearchSeq) return;
            latestFileHits = msg.files;
            latestFileHitsQuery = String(msg.query || '').trim();
            scheduleRender(false);
        }

        function refresh() {
            if (!open) return;
            const sig = computeRefreshSignature();
            if (sig === lastRefreshSig) return;
            lastRefreshSig = sig;
            scheduleRender(false);
        }

        function isOpen() {
            return open;
        }

        function destroy() {
            clearTimeout(fileSearchTimer);
            clearTimeout(armedPowerTimer);
            if (renderRafId !== null && typeof cancelAnimationFrame === 'function') {
                cancelAnimationFrame(renderRafId);
                renderRafId = null;
            }
            open = false;
        }

        // Bind immediately if DOM elements are already present
        if (containerEl) bindEvents();

        return {
            open: openController,
            close,
            isOpen,
            setQuery,
            setFilter,
            onFileSearchResults,
            refresh,
            handleKeydown,
            destroy
        };
    }

    global.AuroraOmni = {
        OMNI_TABS,
        createController,
        tryEvalMath,
        tryConvertUnit,
        tryConvertCurrency,
        tryEvalWorldClock,
        tryParseColor,
        scoreMatch
    };
})(typeof window !== 'undefined' ? window : globalThis);
