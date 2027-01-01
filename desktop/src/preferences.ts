import { read, capturePreferences } from './storage.ts';
import { destination, type Provider, type Target } from './reader.ts';

import { catalog, custom,extension,retired,migrateFallback, type Config } from './services.ts';
export type Remote = {url:string; model:string; voice?:string; prompt?:string;hasKey?:boolean};
export type Preferences = {
    enabled: Provider[];
    order: Provider[];
    first: Target;
    second: Target;
    theme: 'system' | 'light' | 'dark';
    font: number;
    lines: number;
    configs: Record<string, Config>;
    keepContext:boolean;
    history: boolean;
    blur: boolean;
    live: boolean;
    rate: number;
    volume:number;
    accent:'en-US'|'en-GB';
    speechMode:'system'|'web'|'custom'|'plugin';speechPlugin:string;ocrPlugin:string;pluginLanguage:string;
    pronounce:'off'|'word'|'short'|'all';
    voices:Record<string,string>;
    speech?:Remote;
    extractionMode:'system'|'custom'|'plugin';
    vision?:Remote;
    ocrLanguage:string;
    mergeLines:boolean;
    cleanHan:boolean;
    copyExtracted:boolean;
    shade:number;
    phraseLimit:number;
    network:string;
};
export function load(): Preferences {
    const stored = read('preferences', {} as Record<string,any>);
    const firstRun=!stored.order && localStorage.bing===undefined;
    const capture = capturePreferences(stored);
    const configs = capture.configs;
    for (const id of retired) delete configs[id];
    for (const config of Object.values(configs)) if (config) migrateFallback(config);
    if (stored.model && !configs.openai) configs.openai = { model: stored.model };
    const order = [...new Set<string>(Array.isArray(stored.order)? stored.order : firstRun ? ['local','bing']:['bing'])].filter(
        (p) => Object.hasOwn(catalog, p) || (custom(p) && configs[p]) || (extension(p)&&configs[p]?.manifest?.kind==='translate')
    );
    const enabled = order.filter((p) =>
        (Array.isArray(stored.enabled)?stored.enabled: firstRun? ['local','bing']:localStorage.bing === 'false' ? [] : ['bing']).includes(p)
    );
    const defaults: Preferences = {
        first: 'zh-Hans',
        second: 'en',
        theme: 'system',
        font: 16,
        lines: 5,
        keepContext:false,
        history: false,
        blur: true,
        live: false,
        rate: 1,volume:1,accent:'en-US',speechMode:'system',pronounce:'off',voices:{},
        speechPlugin:'',mergeLines:false,cleanHan:true,copyExtracted:false,
        phraseLimit:4,
        ...capture,
        enabled,
        order,
    };
    for (const k of ['first', 'second', 'theme', 'font', 'lines', 'history','keepContext','blur', 'live', 'rate','volume','accent','speechMode','speechPlugin','pronounce','mergeLines','cleanHan','copyExtracted','phraseLimit'] as const) {
        if (typeof stored[k] === typeof defaults[k]) Object.assign(defaults, { [k]: stored[k] });
    }
    for(const k of ['speech','voices'] as const){
        if(stored[k]&&typeof stored[k]==='object'&&!Array.isArray(stored[k]))defaults[k]=stored[k];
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
    const start = list.indexOf(from);
    if (start < 0 || index < 0 || start === index) return;
    list.splice(start, 1);
    list.splice(index, 0, from);
    config.order = list;
    config.enabled = list.filter(id => config.enabled.includes(id));
    save(config);
}
export function chooseTarget(config: Preferences, text: string, source: Target | 'auto'): Target {
    if (source !== 'auto') return source === config.first ? config.second : config.first;
    const chinese = destination(text) === 'en';
    return config.first.startsWith('zh') && chinese ? config.second : config.first;
}
export type HistoryEntry = {
    text: string; result: string; provider: Provider; time: number;
    source?: Target | 'auto'; target?: Target;
};
export function remember(text: string, result: string, provider: Provider, source: Target | 'auto', target: Target) {
    const entries = readHistory().filter((e) => e.text !== text || e.provider !== provider);
    entries.unshift({ text, result, provider, source, target, time: Date.now() });
    let size = 2;
    const keep = entries.slice(0, 1000).filter((e) => {
        size += JSON.stringify(e).length + 1;
        return size <= 1500000;
    });
    localStorage.setItem('history', JSON.stringify(keep));
}
export function readHistory(): HistoryEntry[] {
    return read('history',[]);
}
// A query can finish in the reader while a detail dialog is open in settings.
export function changeHistory(item: HistoryEntry, edit?: Pick<HistoryEntry, 'text' | 'result'>): HistoryEntry[] {
    const entries = readHistory();
    const index = entries.findIndex(e => e.provider === item.provider && e.time === item.time &&
        e.text === item.text && e.result === item.result);
    if (index < 0) throw new Error('这条记录已更新或删除，请重新打开历史记录');
    if (edit) {
        if (entries.some((e, i) => i !== index && e.provider === item.provider && e.text === edit.text))
            throw new Error('该服务已有相同原文的记录');
        entries[index] = { ...entries[index], ...edit };
    } else entries.splice(index, 1);
    const data = JSON.stringify(entries);
    if (edit && data.length > 1500000) throw new Error('历史记录已满，请缩短内容或清理旧记录');
    localStorage.setItem('history', data);
    return entries;
}
export function guess(text: string): Target {
    if (/[\p{Script=Hiragana}\p{Script=Katakana}]/u.test(text)) return 'ja';
    if (/\p{Script=Hangul}/u.test(text)) return 'ko';
    if (/\p{Script=Arabic}/u.test(text)) return 'ar';
    if (/\p{Script=Thai}/u.test(text)) return 'th';
    if (/\p{Script=Devanagari}/u.test(text)) return 'hi';
    if (/[ієїґ]/iu.test(text)) return 'uk';
    if (/\p{Script=Cyrillic}/u.test(text)) return 'ru';
    return destination(text) === 'en' ? 'zh-Hans' : 'en';
}

export type Word = { context?:string;text: string; result: string; provider: string; name: string; time: number };
export function vocabulary(): Word[] {
    return read('vocabulary',[]);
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
