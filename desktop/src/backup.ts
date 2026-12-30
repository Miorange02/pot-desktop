import type { Preferences, Word } from './preferences';
import type { Config } from './services';
import { languages } from './reader.ts';
import { catalog, custom, protocols } from './services.ts';

const options = ['first', 'second', 'theme', 'font', 'lines', 'blur', 'live', 'rate'] as const;
const fields = ['name', 'model', 'url', 'prompt', 'protocol', 'app', 'domain', 'body', 'pointer', 'auth'] as const;
type Backup = {
    format: 'pot-portable-v1';
    settings: Pick<Preferences, (typeof options)[number]>;
    services: { id: string; config: Config; enabled: boolean }[];
    hotkeys: string[];
};
function allowedConfig(input: Config) {
    const config: Config = {};
    if (typeof input.stream === 'boolean') config.stream = input.stream;
    for (const field of fields) {
        const value = input[field];
        if (value === undefined) continue;
        if (typeof value !== 'string' || value.length > 65536) throw Error('服务配置有误');
        config[field] = value;
    }
    return config;
}
export function backup(prefs: Preferences, hotkeys: string[]) {
    const settings = Object.fromEntries(options.map((k) => [k, prefs[k]]));
    const services = prefs.order.map((id) => ({
        id,
        enabled: prefs.enabled.includes(id),
        config: allowedConfig(prefs.configs[id] ?? {}),
    }));
    return JSON.stringify({ format: 'pot-portable-v1', settings, services, hotkeys }, null, 2);
}
export function parseBackup(raw: string): Backup {
    const data: Backup = JSON.parse(raw.replace(/^\uFEFF/, ''));
    const fail = () => {
        throw Error('请选择 Pot 导出的有效配置文件');
    };
    if (
        data?.format !== 'pot-portable-v1' ||
        !data.settings ||
        !Array.isArray(data.services) ||
        !Array.isArray(data.hotkeys)
    )
        fail();
    const s = data.settings;
    if (
        !Object.hasOwn(languages, s.first) ||
        !Object.hasOwn(languages, s.second) ||
        !['light', 'dark', 'system'].includes(s.theme) ||
        !Number.isInteger(s.font) ||
        s.font < 13 ||
        s.font > 24 ||
        ![4, 5].includes(s.lines) ||
        typeof s.blur !== 'boolean' ||
        typeof s.live !== 'boolean' ||
        !Number.isFinite(s.rate) ||
        s.rate < 0.5 ||
        s.rate > 2
    )
        fail();
    if (
        data.hotkeys.length !== 4 ||
        !data.hotkeys.every(
            (x) =>
                typeof x === 'string' &&
                (x === '' || /^(?:(?:Ctrl|Alt|Shift|Super)\+){1,4}(?:[A-Z0-9]|F[0-9]{1,2})$/.test(x))
        )
    )
        fail();
    const seen = new Set<string>();
    for (const item of data.services) {
        const { id, config: c } = item;
        if (
            typeof id !== 'string' ||
            seen.has(id) ||
            typeof item.enabled !== 'boolean' ||
            !c ||
            typeof c !== 'object' ||
            Array.isArray(c)
        )
            fail();
        seen.add(id);
        item.config = allowedConfig(c);
        if (custom(id)) {
            if (!c.name?.trim() || !Object.hasOwn(protocols, c.protocol || '')) fail();
            if (c.protocol === 'json') JSON.parse(c.body ?? '');
        } else if (!Object.hasOwn(catalog, id)) fail();
        if (custom(id) || id === 'lingva') {
            const url = new URL(c.url || '');
            if (
                url.username ||
                url.password ||
                url.search ||
                url.hash ||
                !(
                    url.protocol === 'https:' ||
                    (url.protocol === 'http:' && ['127.0.0.1', 'localhost', '[::1]'].includes(url.hostname))
                )
            )
                fail();
        }
    }
    return data;
}
export function mergeBackup(prefs: Preferences, data: Backup): Preferences {
    const next = {
        ...prefs,
        configs: { ...prefs.configs },
        order: data.services.map((s) => s.id),
        enabled: [] as string[],
    };
    for (const k of options) Object.assign(next, { [k]: data.settings[k] });
    // Do not change existing credentials or send text to an imported custom endpoint on the next hotkey.
    for (const { id, config, enabled } of data.services) {
        if (custom(id) && prefs.order.includes(id)) {
            if (prefs.enabled.includes(id)) next.enabled.push(id);
            continue;
        }
        next.configs[id] = { ...config, hasKey: prefs.configs[id]?.hasKey ?? false, revision: Date.now() };
        if (enabled && !custom(id) && id !== 'lingva' && (catalog[id].free || next.configs[id].hasKey))
            next.enabled.push(id);
    }
    for (const id of prefs.order)
        if (!next.order.includes(id)) {
            next.order.push(id);
            if (prefs.enabled.includes(id)) next.enabled.push(id);
        }
    return next;
}

function cell(value: string) {
    // Prevent spreadsheets from evaluating selected text as a formula.
    const safe = /^\s*[=+@-]|^[\t\r\n]/.test(value) ? "'" + value : value;
    return '"' + safe.replaceAll('"', '""') + '"';
}
export function csv(words: Word[]) {
    const rows = words.map((w) => [w.text, w.result, w.name, new Date(w.time).toISOString()].map(cell).join(','));
    return '\uFEFF原文,释义,来源,收藏时间 UTC\r\n' + rows.join('\r\n');
}
function html(value: string) {
    return value
        .replaceAll('&', '&amp;')
        .replaceAll('<', '&lt;')
        .replaceAll('>', '&gt;')
        .replaceAll('"', '&quot;')
        .replace(/\r\n?|\n/g, '<br>')
        .replaceAll('\t', '&#9;')
        .replace(/^#/, '&#35;');
}
export function anki(words: Word[]) {
    const entries = new Map<string, string[]>();
    for (const w of words) {
        const meanings = entries.get(w.text) ?? [];
        meanings.push('<b>' + html(w.name) + '</b><br>' + html(w.result));
        entries.set(w.text, meanings);
    }
    return (
        '#separator:tab\n#html:true\n' +
        Array.from(entries, ([word, meanings]) => html(word) + '\t' + meanings.join('<br><br>')).join('\n')
    );
}
