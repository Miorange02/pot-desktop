import type {Answer,Entry} from './dictionary';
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
export type Provider = string;
export type Request = {
    source: Target | 'auto';
    provider: Provider;
    text: string;
    target: Target;
    config: import('./services').Config;
};
export type Card = {
    original?: string;
    entry?:Entry;
    language?:Target;
    via?:string;
    busy?: boolean;
    provider: Provider;
    result?: string;
    error?: string;
    cached?: boolean;
};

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
    private cache = new Map<string, Answer>();
    private cacheUnits = 0;
    private generation = 0;

    private remove(key: string) {
        const value = this.cache.get(key);
        if (value !== undefined) {
            this.cacheUnits -= key.length + value.text.length;
            this.cache.delete(key);
        }
    }
    private begin: (id: number) => Promise<void>;
    private send: (id: number, req: Request, progress: (delta: string) => void) => Promise<string|Answer>;

    constructor(
        begin: (id: number) => Promise<void>,
        send: (id: number, req: Request, progress: (delta: string) => void) => Promise<string|Answer>
    ) {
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
                const { provider, text, target, config } = req;
                if (!text.trim()) return;
                const key = JSON.stringify([provider, text, req.source, target, config]);
                let done = false;
                let partial = '';
                try {
                    const cached = refresh ? undefined : this.cache.get(key);
                    const response =
                        cached ??
                        (await this.send(id, req, (delta) => {
                            if (done || id !== this.generation) return;
                            partial += delta;
                            render({ provider, busy: true, result: partial });
                        }));
                    if (id !== this.generation) return;
                    const answer=typeof response==='string'?{text:response}:response;
                    const result=answer.text;
                    if (!result.trim()) throw new Error('服务未返回译文');
                    this.remove(key);
                    this.cache.set(key, answer);
                    this.cacheUnits += key.length + result.length;
                    while (this.cache.size > 200 || this.cacheUnits > 128 * 1024)
                        this.remove(this.cache.keys().next().value!);
                    render({ provider, result,...(answer.entry?{entry:answer.entry}:{}), cached: cached !== undefined });
                } catch (error) {
                    if (id === this.generation) render({ provider, error: String(error) });
                } finally {
                    done = true;
                }
            })
        );
    }
}
