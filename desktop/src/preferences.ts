import { destination, type Provider, type Target } from './reader';

export const names = {
    bing: '必应翻译',
    openai: 'OpenAI',
    chatgpt: 'ChatGPT · Codex',
    google: '谷歌翻译',
    ecdict: 'ECDICT 英汉词典',
    ollama: 'Ollama',
};
export const providers = Object.keys(names) as Provider[];
export function logo(p: Provider) {
    if (p === 'ollama') return '/logo/ollama.png';
    return '/logo/' + (p === 'chatgpt' ? 'openai' : p) + '.svg';
}
export type Preferences = {
    enabled: Provider[];
    order: Provider[];
    first: Target;
    second: Target;
    theme: 'system' | 'light' | 'dark';
    font: number;
    lines: number;
    model: string;
    ollama: string;
    history: boolean;
    blur: boolean;
    live: boolean;
    rate: number;
};
export function load(): Preferences {
    return {
        enabled: localStorage.bing === 'false' ? [] : ['bing'],
        order: providers,
        first: 'zh-Hans',
        second: 'en',
        theme: 'system',
        font: 16,
        lines: 5,
        model: 'gpt-4.1-mini',
        ollama: localStorage.model || 'qwen2.5:3b',
        history: false,
        blur: true,
        live: false,
        rate: 1,
        ...JSON.parse(localStorage.getItem('preferences') || '{}'),
    };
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
