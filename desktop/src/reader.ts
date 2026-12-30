export const languages = {
    'zh-Hans': '简体中文',
    'zh-Hant': '繁體中文',
    en: '英语',
    ja: '日语',
    ko: '韩语',
    fr: '法语',
    de: '德语',
    es: '西班牙语',
    it: '意大利语',
    pt: '葡萄牙语',
    ru: '俄语',
    nl: '荷兰语',
    pl: '波兰语',
    uk: '乌克兰语',
    vi: '越南语',
    th: '泰语',
    id: '印尼语',
    ms: '马来语',
    ar: '阿拉伯语',
    hi: '印地语',
    tr: '土耳其语',
} as const;
export type Target = keyof typeof languages;
export type Provider = 'bing' | 'google' | 'openai' | 'chatgpt' | 'ecdict' | 'ollama';
export type Request = { source: Target | 'auto'; provider: Provider; text: string; target: Target; model: string };
export type Card = { busy?: boolean; provider: Provider; result?: string; error?: string; cached?: boolean };

// Choose a destination, never claim that we know the exact source language.
export function destination(text: string, manual?: Target): Target {
    if (manual) return manual;
    if (/[\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}]/u.test(text)) return 'zh-Hans';
    const han = text.match(/\p{Script=Han}/gu)?.length ?? 0;
    if (!han) return 'zh-Hans';
    const words = text.replace(/\p{Script=Han}/gu, ' ').match(/[\p{L}\p{M}]+/gu)?.length ?? 0;
    return han > words ? 'en' : 'zh-Hans';
}

export class Reader {
    private cache = new Map<string, string>();
    private generation = 0;
    private begin: (id: number) => Promise<void>;
    private send: (id: number, req: Request) => Promise<string>;

    constructor(begin: (id: number) => Promise<void>, send: (id: number, req: Request) => Promise<string>) {
        this.begin = begin;
        this.send = send;
    }

    cancel() {
        void this.begin(++this.generation).catch(() => {
            // Even when the native window is closing, stale results stay invalid.
        });
    }

    async run(requests: Request[], render: (card: Card) => void, refresh = false) {
        const id = ++this.generation;
        await this.begin(id);
        if (id !== this.generation) return;
        await Promise.all(
            requests.map(async (req) => {
                const { provider, text, target, model } = req;
                if (!text.trim()) return;
                const key = JSON.stringify([provider, text, req.source, target, model]);
                try {
                    const cached = refresh ? undefined : this.cache.get(key);
                    const result = cached ?? (await this.send(id, req));
                    if (id !== this.generation) return;
                    if (!result.trim()) throw new Error('服务未返回译文');
                    this.cache.delete(key);
                    this.cache.set(key, result);
                    if (this.cache.size > 200) this.cache.delete(this.cache.keys().next().value!);
                    render({ provider, result, cached: cached !== undefined });
                } catch (error) {
                    if (id === this.generation) render({ provider, error: String(error) });
                }
            })
        );
    }
}
