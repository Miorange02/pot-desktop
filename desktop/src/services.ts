import directory from '../src-tauri/services/catalog.json' with { type: 'json' };
export type Config = {
    name?: string;
    model?: string;
    url?: string;
    prompt?: string;
    protocol?: string;
    hasKey?: boolean;
    stream?: boolean;
    app?: string;
    domain?: string;
    body?: string;
    pointer?: string;
    auth?: string;
    revision?: number;
};
type Spec = Config & { name: string; group: string; icon?: string; free?: boolean };
export const catalog: Record<string, Spec> = directory;
export const custom = (id: string) => /^custom-[a-f0-9-]{36}$/.test(id);
export const serviceName = (id: string, configs: Record<string, Config>) =>
    configs[id]?.name || catalog[id]?.name || '已移除的服务';
export function logo(id: string) {
    return custom(id) ? '/icon.svg' : '/logo/' + (catalog[id]?.icon || id + '.svg');
}
export const protocols: Record<string, string> = {
    chat: 'OpenAI Chat Completions',
    responses: 'OpenAI Responses',
    claude: 'Claude Messages',
    gemini: 'Gemini',
    deeplx: 'DeepLX',
    json: '自定义 JSON POST',
};
export function defaults(p: string): Config {
    const spec = catalog[p];
    if (custom(p))
        return {
            name: '',
            url: '',
            protocol: 'chat',
            model: '',
            body: '{"q":"{text}","source":"{source}","target":"{target}"}',
            pointer: '/translatedText',
            auth: 'bearer',
        };
    if (spec?.model)
        return { model: spec.model, stream: ['chat', 'claude', 'responses'].includes(spec.protocol || '') };
    if (p === 'lingva') return { url: spec.url };
    if (p === 'baidu_field') return { domain: 'it' };
    return {};
}
export function extract(id: string, response: string) {
    if (id !== 'cambridge_dict' && id !== 'bing_dict') return response;
    // Parse an inert fragment. Only plain text is passed to cards, history and speech.
    const template = document.createElement('template');
    template.innerHTML = response;
    const doc = template.content;
    const parts: string[] = [];
    const add = (s: string) => {
        const value = s.replace(/\s+/g, ' ').trim();
        if (value && !parts.includes(value)) parts.push(value);
    };
    const text = (el: ParentNode, selector: string) => el.querySelector(selector)?.textContent?.trim() || '';
    if (id === 'cambridge_dict') {
        for (const el of doc.querySelectorAll('.dpron-i')) add(text(el, '.region') + ' ' + text(el, '.pron'));
        for (const block of doc.querySelectorAll('.def-block')) {
            add(text(block, '.def') + ' ' + text(block, '.def-body .trans'));
            const example = text(block, '.examp .eg');
            if (example) add('例  ' + example);
        }
    } else {
        for (const el of doc.querySelectorAll('.hd_prUS,.hd_pr')) add(el.textContent || '');
        for (const el of doc.querySelectorAll('.qdef li')) add(el.textContent || '');
        if (!parts.length) add(doc.querySelector('meta[name="description"]')?.getAttribute('content') || '');
    }
    if (!parts.length) throw '未找到该词条或词典页面已变化';
    return parts.slice(0, 60).join('\n');
}
