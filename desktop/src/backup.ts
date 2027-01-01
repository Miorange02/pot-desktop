import type { Preferences, Word } from './preferences';
import type { Config } from './services';
import { languages } from './reader.ts';
import { catalog, custom, protocols,extension,sites,retired,migrateFallback } from './services.ts';

import {scopes} from './routing.ts';
export const supportedHotkeyCount=(n:number)=>[4,8,9].includes(n);
const options = ['phraseLimit','volume','accent','pronounce','mergeLines','cleanHan','copyExtracted','shade','first', 'second', 'theme', 'font', 'lines', 'blur', 'live', 'rate'] as const;
const fields = ['name', 'model', 'url', 'prompt', 'protocol', 'app', 'domain', 'body', 'pointer', 'auth','after','site'] as const;
type Backup = {
    format: 'pot-portable-v1';
    settings: Pick<Preferences, (typeof options)[number]>;
    services: { id: string; config: Config; enabled: boolean }[];
    hotkeys: string[];
};
function allowedConfig(input: Config) {
    const config: Config = {};
    if(input.scope!==undefined){
        if(!Object.hasOwn(scopes,input.scope))throw Error('查询范围无效');
        config.scope=input.scope;
    }
    if(input.temperature!==undefined){
        if(!Number.isFinite(input.temperature)||input.temperature<0||input.temperature>2)throw Error('温度无效');
        config.temperature=input.temperature;
    }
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
    const services = prefs.order.filter(id=>!extension(id)).map(id=>{
        const config=allowedConfig(prefs.configs[id]??{});
        if(config.after&&extension(config.after)){
            delete config.after;
            config.scope='manual';
        }
        return {id,enabled:prefs.enabled.includes(id),config}
    });
    return JSON.stringify({ format: 'pot-portable-v1', settings, services, hotkeys }, null, 2);
}
export function parseBackup(raw: string): Backup {
    const data: Backup = JSON.parse(raw.replace(/^\uFEFF/, ''));
    const fail = () => {
        throw Error('请选择 pico 或 Pot 导出的有效配置文件');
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
        s.rate > 2 ||
        (s.volume!==undefined && (!Number.isFinite(s.volume)||s.volume<0||s.volume>1)) ||
        (s.accent!==undefined && !['en-GB','en-US'].includes(s.accent)) ||
        (s.pronounce!==undefined && !['word','short','off','all'].includes(s.pronounce)) ||
        (s.shade!==undefined && (!Number.isFinite(s.shade)||s.shade<0.2||s.shade>0.8)) ||
        (s.phraseLimit!==undefined && ![2,3,4,5,6,7,8].includes(s.phraseLimit)) ||
        [s.mergeLines,s.cleanHan,s.copyExtracted].some(v=>v!==undefined&&typeof v!=='boolean')
    )
        fail();
    if (
        !supportedHotkeyCount(data.hotkeys.length) ||
        !data.hotkeys.every(
            (x) =>
                typeof x === 'string' &&
                (x === '' || /^(?:(?:Ctrl|Alt|Shift|Super)\+){1,4}(?:[A-Z0-9]|F[0-9]{1,2})$/.test(x))
        )
    )
        fail();
    data.services = data.services.filter(item => !retired.has(item?.id));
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
        migrateFallback(item.config);
        if(c.site&&!Object.hasOwn(sites[id]??{},c.site))fail();
        if (custom(id)) {
            if (!c.name?.trim() || !Object.hasOwn(protocols, c.protocol || '')) fail();
            if (c.protocol === 'json') JSON.parse(c.body ?? '');
        } else if (!Object.hasOwn(catalog, id)) fail();
        if (custom(id) || (id === 'deepl_cloud' && c.url)) {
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
    for(const item of data.services){
        const visited=new Set([item.id]);
        let after=item.config.after;
        while(after){
            if(!seen.has(after)||visited.has(after))fail();
            visited.add(after);
            after=data.services.find(x=>x.id===after)?.config.after;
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
    for (const k of options) {
        if(data.settings[k]===undefined)continue;
        if(k==='pronounce'&&['custom','plugin','web'].includes(prefs.speechMode))continue;
        Object.assign(next, { [k]: data.settings[k] });
    }
    // Do not change existing credentials or send text to an imported custom endpoint on the next hotkey.
    for (const { id, config, enabled } of data.services) {
        if (custom(id) && prefs.order.includes(id)) {
            if (prefs.enabled.includes(id)) next.enabled.push(id);
            continue;
        }
        const changed = id === 'deepl_cloud' && (config.url || '') !== (prefs.configs[id]?.url || '');
        next.configs[id] = { ...config, hasKey: !changed && !!prefs.configs[id]?.hasKey, revision: Date.now() };
        if (enabled && !custom(id) && (catalog[id].free || next.configs[id].hasKey))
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
    const context=words.some(w=>w.context);
    const rows = words.map((w) => [w.text, w.result, w.name, new Date(w.time).toISOString(),...(context?[w.context||'']:[])].map(cell).join(','));
    return '\uFEFF原文,释义,来源,收藏时间 UTC'+(context?',原句':'')+'\r\n' + rows.join('\r\n');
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
        meanings.push('<b>' + html(w.name) + '</b><br>' + html(w.result)+(w.context?'<br><i>'+html(w.context)+'</i>':''));
        entries.set(w.text, meanings);
    }
    return (
        '#separator:tab\n#html:true\n' +
        Array.from(entries, ([word, meanings]) => html(word) + '\t' + meanings.join('<br><br>')).join('\n')
    );
}
