import directory from '../src-tauri/services/catalog.json' with { type: 'json' };
export const pluginNames={translate:'翻译',tts:'发音',recognize:'文字提取',collection:'收藏'} as const;
export type Manifest={name:string;kind:keyof typeof pluginNames;needs:{display:string;key:string;options:Record<string,string>|null}[];language?:Record<string,string>};
export const extension=(id:string)=>/^plugin-[0-9a-f]{32}$/.test(id);
export const plugins=(configs:Record<string,Config>,kind:keyof typeof pluginNames)=>Object.keys(configs).filter(id=>extension(id)&&configs[id]?.manifest?.kind===kind);
export type Config = {
    manifest?:Manifest;
    digest?:string;
    name?: string;
    scope?:import('./routing').Scope;
    after?:string;
    network?:string;
    site?:string;
    temperature?:number;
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
type Spec = Config & { name: string; group: string; icon?: string; free?: boolean;offline?:boolean };
export const sites: Record<string, Record<string, string>> = {
    google: {'':'translate.googleapis.com',web:'translate.google.com'},
    bing_dict:{'':'cn.bing.com',global:'www.bing.com'}
};
// Only used to migrate settings written by earlier portable builds.
export const retired = new Set(['transmart', 'deepl', 'lingva', 'ecdict']);
export function migrateFallback(config: Config) {
    if (config.after && retired.has(config.after)) {
        delete config.after;
        config.scope = 'manual';
    }
}
export const catalog: Record<string, Spec> = directory;
export const custom = (id: string) => /^custom-[a-f0-9-]{36}$/.test(id);
export const serviceName = (id: string, configs: Record<string, Config>) =>
    configs[id]?.name || catalog[id]?.name || '已移除的服务';
export function logo(id: string) {
    return custom(id)||extension(id) ? '/icon.png' : '/logo/' + (catalog[id]?.icon || id + '.svg');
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
    if (p === 'deepl_cloud') return { url: '' };
    if (p === 'baidu_field') return { domain: 'it' };
    return {};
}
