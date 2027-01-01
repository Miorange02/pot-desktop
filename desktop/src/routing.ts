import {catalog,type Config} from './services.ts';
import type { Target } from './reader.ts';

export const scenes={word:'单词',phrase:'短语',sentence:'句子'} as const;
export type Scene=keyof typeof scenes;
export const scopes={auto:'智能选择',word:'仅单词',short:'单词和短语',sentence:'仅句子',all:'全部',manual:'手动点开'} as const;
export type Scope=keyof typeof scopes;
export type Route={id:string;query:string;reason?:string;blocked?:boolean;after?:string};
export const dictionary=(id:string)=>catalog[id]?.group==='词典';
export const english=(s:string)=>/^[\p{Script=Latin}\p{M}]+(?:['’\-‐‑][\p{Script=Latin}\p{M}]+)*(?: +[\p{Script=Latin}\p{M}]+(?:['’\-‐‑][\p{Script=Latin}\p{M}]+)*)*$/u.test(s);
export function term(text:string){
    return text.trim().replace(/^[\s"'“‘«（(【\[]+|[\s"'”’»）)】\].,，。!！?？:：;；]+$/gu,'').replace(/\s+/g,' ');
}
// Route by shape, not an extra detection call. Preserve verbatim text for translators.
export function classify(text:string,phraseLimit=4):Scene {
    const trimmed=text.trim();
    const clean=term(text);
    if(!clean || /[\r\n\u2028\u2029]/.test(trimmed) || clean.length>100)return 'sentence';
    if(/^\p{Script=Han}+$/u.test(clean)){
        if(/[？。！]/.test(trimmed) || /[吗呢吧呀]$/u.test(clean))return 'sentence';
        return Array.from(clean).length<=4?'word':'sentence';
    }
    const tokens=clean.split(' ');
    if(tokens.length>phraseLimit||!english(clean))return 'sentence';
    if(tokens.length===1)return 'word';
    if(/[.!?。！？]["'”’»）)]*$/.test(trimmed))return 'sentence';
    if(/^(?:i|you|we|they|he|she|it)(?:['’](?:d|m|ll|ve|s|re))?\s/i.test(clean))return 'sentence';
    if(/^(?:how|who|what|where|when|why|can|will|would|could|did|are|is|do|does|please)\s/i.test(clean))return 'sentence';
    if(/\s(?:am|is|are|was|were|has|have|had|must|will|shall|should|can|could|would|does|did)\s/i.test(clean))return 'sentence';
    return 'phrase';
}
export function plan(
    ids:string[],configs:Record<string,Config>,text:string,from:Target|'auto',to:Target,scene:Scene,network:string
):Route[]{
    const key=term(text);
    const en=english(key)&&['auto','en'].includes(from);
    const zh=/^\p{Script=Han}+$/u.test(key)&&['auto','zh-Hans','zh-Hant'].includes(from);
    return ids.map(id=>{
        const cfg=configs[id]??{};
        const dict=dictionary(id);
        const r:Route={id,query:dict?key:text};
        const stop=(reason:string):Route=>({...r,blocked:true,reason});
        if(network==='offline'&&id!=='local')return stop('仅离线模式');
        if(dict){
            if(!key || key.length>100||key.split(' ').length>8||/[\r\n]/.test(text.trim()))return stop('选取单词或短语');
            const supportsEnglish=en&&(to.startsWith('zh')||(id==='cambridge_dict'&&to==='en'));
            if(!supportsEnglish&&!(id==='bing_dict'&&zh&&to==='en'))return stop(id==='bing_dict'?'仅中英互查':id==='cambridge_dict'?'仅英汉或英英':'仅英汉');
        }
        const scope=cfg.scope && cfg.scope!=='auto'?cfg.scope:dict?'short':'all';
        if(scope==='manual')r.reason='按需查询';
        else if(scope==='short'&&scene==='sentence')r.reason='单词和短语';
        else if(scope==='word'&&scene!=='word')r.reason='仅单词';
        else if(scope==='sentence'&&scene!=='sentence')r.reason='仅句子';
        if(cfg.after && cfg.after!==id){
            r.after=cfg.after;
            r.reason??='失败时备用';
        }
        return r;
    })
}

// Respect the caret range instead of searching for the first matching word in the document.
export function snippet(text:string,start:number,end:number){
    if(end<=start||start<0||end>text.length||end-start>200)return '';
    const part=text.slice(start,end);
    const left=text.slice(0,start).split(/[。！？!?\r\n]|\.(?=\s)/u).at(-1)??'';
    const right=text.slice(end).match(/^[^\r\n]*?(?:[。！？!?]|\.(?=\s|$)|\r|\n|$)/u)?.[0]??'';
    const a=Array.from(left),b=Array.from(right);
    return ((a.length>100?'…':'')+a.slice(-100).join('')+part+b.slice(0,100).join('')+(b.length>100?'…':'')).trim();
}

// Offline reading can still expose individual dictionary lookups for a sentence.
// match.index has the same UTF-16 unit as textarea selectionStart.
export function pickWords(text:string) {
    const full=term(text);
    const seen=new Set<string>();
    const choices:{word:string;start:number;end:number}[]=[];
    for(const match of text.matchAll(/[\p{Script=Latin}\p{M}]+(?:['’\-‐‑][\p{Script=Latin}\p{M}]+)*/gu)){
        const word=match[0];
        const key=word.toLowerCase();
        if(word.length>40||seen.has(key)||word===full)continue;
        seen.add(key);
        choices.push({word,start:match.index,end:match.index+word.length});
        if(choices.length===12)break;
    }
    return choices;
}
