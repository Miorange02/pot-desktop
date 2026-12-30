import { destination, type Provider, type Target } from './reader';

import { catalog, custom, type Config } from './services';
export type Preferences = {
    enabled: Provider[];
    order: Provider[];
    first: Target;
    second: Target;
    theme: 'system' | 'light' | 'dark';
    font: number;
    lines: number;
    configs: Record<string, Config>;
    history: boolean;
    blur: boolean;
    live: boolean;
    rate: number;
};
export function load(): Preferences {
    const stored = JSON.parse(localStorage.getItem('preferences') || '{}');
    const configs = stored.configs ?? {};
    if (stored.model && !configs.openai) configs.openai = { model: stored.model };
    const order = [...new Set<string>(stored.order ?? ['bing'])].filter(
        (p) => Object.hasOwn(catalog, p) || (custom(p) && configs[p])
    );
    const enabled = order.filter((p) =>
        (stored.enabled ?? (localStorage.bing === 'false' ? [] : ['bing'])).includes(p)
    );
    const defaults: Preferences = {
        first: 'zh-Hans',
        second: 'en',
        theme: 'system',
        font: 16,
        lines: 5,
        history: false,
        blur: true,
        live: false,
        rate: 1,

        enabled,
        order,
        configs,
    };
    for (const k of ['first', 'second', 'theme', 'font', 'lines', 'history', 'blur', 'live', 'rate'] as const) {
        if (typeof stored[k] === typeof defaults[k]) Object.assign(defaults, { [k]: stored[k] });
    }
    return defaults;
}
export function save(config: Preferences) {
    localStorage.setItem('preferences', JSON.stringify(config));
}
export function toggle(config: Preferences, p: Provider, on: boolean) {
    config.enabled = config.order.filter((id) => (id === p ? on : config.enabled.includes(id)));
    save(config);
}
export function reorder(config: Preferences, from: Provider, to: Provider) {
    const list = [...config.order];
    const index = list.indexOf(to);
    list.splice(list.indexOf(from), 1);
    list.splice(index, 0, from);
    config.order = list;
    save(config);
}
export function chooseTarget(config: Preferences, text: string, source: Target | 'auto'): Target {
    if (source !== 'auto') return source === config.first ? config.second : config.first;
    const chinese = destination(text) === 'en';
    return config.first.startsWith('zh') && chinese ? config.second : config.first;
}
export function remember(text: string, result: string, provider: Provider) {
    const entries = readHistory().filter((e) => e.text !== text || e.provider !== provider);
    entries.unshift({ text, result, provider, time: Date.now() });
    let size = 2;
    const keep = entries.slice(0, 1000).filter((e) => {
        size += JSON.stringify(e).length + 1;
        return size <= 1500000;
    });
    localStorage.setItem('history', JSON.stringify(keep));
}
export function readHistory(): { text: string; result: string; provider: Provider; time: number }[] {
    return JSON.parse(localStorage.getItem('history') || '[]');
}
export function speak(text: string, lang: Target | 'auto', rate: number) {
    if (!window.speechSynthesis) return;
    speechSynthesis.cancel();
    const u = new SpeechSynthesisUtterance(text);
    u.lang = lang === 'auto' ? guess(text) : lang;
    u.rate = rate;
    speechSynthesis.speak(u);
}
export function guess(text: string): Target {
    if (/[\p{Script=Hiragana}\p{Script=Katakana}]/u.test(text)) return 'ja';
    if (/\p{Script=Hangul}/u.test(text)) return 'ko';
    return destination(text) === 'en' ? 'zh-Hans' : 'en';
}

export type Word = { text: string; result: string; provider: string; name: string; time: number };
export function vocabulary(): Word[] {
    return JSON.parse(localStorage.getItem('vocabulary') || '[]');
}
export function saveWords(words: Word[]) {
    localStorage.setItem('vocabulary', JSON.stringify(words));
}
export function toggleWord(item: Word) {
    const words = vocabulary();
    const kept = words.filter((v) => v.text !== item.text || v.provider !== item.provider);
    if (kept.length === words.length) kept.unshift(item);
    saveWords(kept);
}
