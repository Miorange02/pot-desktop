import {dictionary} from './routing.ts';
export type Entry={
    word:string; phonetics: {label:string;ipa:string}[]; meanings:{part:string;text:string; example?:string}[];
    forms?:string;tags?:string;lemma?:string;lemmaMeaning?:string;
};
export type Answer={text:string;entry?:Entry};
const pos:Record<string,string>={p:'过去式',d:'过去分词',i:'现在分词','3':'第三人称单数',s:'复数',r:'比较级',t:'最高级'};
const shape=(codes:string)=>Array.from(codes,x=>pos[x]).filter(Boolean).join(' / ');
function normalized(s?:string|null){return (s??'').replace(/\s+/g,' ').trim()}
function add(entry:Entry,part:string,text:string,example?:string){
    text=normalized(text);
    if(!text||entry.meanings.some(v=>v.part===part&&v.text===text)||entry.meanings.length>=50)return;
    entry.meanings.push({part:normalized(part),text,example:normalized(example)});
}
function meaning(entry:Entry,line:string){
    const match=line.match(/^([a-z]{1,9}\.|\[[^\]]{1,6}\])\s*(.*)$/i);
    if(match)add(entry,match[1],match[2]);else add(entry,'',line);
}
function local(raw:string,entry:Entry){
    const d=JSON.parse(raw);
    entry.word=d.word;
    if(d.phonetic)entry.phonetics.push({label:'',ipa:d.phonetic});
    const forms:string[]=[];
    let inflection='';
    for(const f of String(d.baseExchange||d.exchange||'').split('/')){
        const [codes,value]=f.split(':');
        if(!value)continue;
        if(value===entry.word)inflection=shape(codes);
        else if(shape(codes))forms.push(shape(codes)+' '+value);
    }
    if(d.lemma)entry.lemma=(inflection?inflection+' · ':'')+'原形 '+d.lemma;
    if(d.lemmaMeaning)entry.lemmaMeaning=d.lemma+'  '+d.lemmaMeaning;
    if(forms.length)entry.forms=forms.join('   ');
    entry.tags=String(d.tags||'').split(' ').filter(Boolean).map(t=>({zk:'中考',gk:'高考',ky:'考研',cet4:'四级',cet6:'六级'}[t]??t.toUpperCase())).join(' · ');
    for(const line of d.meaning.split('\n'))meaning(entry,line);
}
function read(parent:ParentNode,selector:string){return normalized(parent.querySelector(selector)?.textContent)}
function bing(doc:DocumentFragment,entry:Entry){
    const root=doc.querySelector('.qdef,#dict_def,.dictDef')??doc;
    const headword=read(root,'.hd_div strong,.hd_area h1,#headword');
    if(headword)entry.word=headword;
    for(const n of root.querySelectorAll('.hd_prUS,.hd_pr,.hd_prUK,.pronunciation')){
        const value=normalized(n.textContent);
        if(!value)continue;
        const label=n.classList.contains('hd_prUS')||/^美/.test(value)?'美':'英';
        if(!entry.phonetics.some(v=>v.label===label))entry.phonetics.push({label,ipa:value.replace(/^[英美]\s*/,'')});
    }
    for(const li of root.querySelectorAll('li')){
        const part=read(li,'.pos,.pos_web,.pos_box');
        const def=read(li,'.def,.definition,.def_list');
        if(def)add(entry,part,def);
        else if(root!==doc && !part && !li.querySelector('button,script,style,ul') && /\p{Script=Han}/u.test(li.textContent||''))meaning(entry,normalized(li.textContent));
    }
    if(!entry.meanings.length) for(const el of doc.querySelectorAll('.qdef .def,.def_area .def,.qdef .def_list')) add(entry,'',normalized(el.textContent));
    entry.forms=read(root,'.hd_if,.hd_div1 .in_tip');
    // Only use a description explicitly identified as this headword's definition.
    if(!entry.meanings.length){
        const meta=normalized(doc.querySelector('meta[name="description"],meta[property="og:description"]')?.getAttribute('content'));
        const match=meta.match(/提供\s*(.+?)\s*的(?:英文|中文)?释义[，,:：\s]+(.+)/);
        if(match && normalized(match[1]).toLowerCase()===entry.word.toLowerCase())add(entry,'',match[2]);
    }
}
function cambridge(doc:DocumentFragment,entry:Entry){
    entry.word=read(doc,'.hw.dhw,.headword .hw')||entry.word;
    for(const el of doc.querySelectorAll('.dpron-i,.pron-info')){
        const label=read(el,'.region').toLowerCase()==='us'?'美':'英';
        const ipa=read(el,'.pron,.ipa');
        if(ipa&&!entry.phonetics.some(v=>v.label===label))entry.phonetics.push({label,ipa});
    }
    for(const block of doc.querySelectorAll('.def-block,.ddef_block')){
        if(block.getAttribute('data-wl-senseid')?.includes('panel'))continue;
        const parent=block.closest('.entry-body__el,.pr.entry-body,.entry');
        const part=parent?read(parent,'.posgram .pos,.posgram,.pos'):'';
        const def=read(block,'.def,.ddef_d');
        const cn=read(block,'.def-body .trans,.ddef_b .dtrans');
        const sentence=read(block,'.examp .eg,.dexamp .deg');
        const translation=read(block,'.examp .trans,.dexamp .dtrans');
        add(entry,part,[cn,def].filter(Boolean).join('  ·  '),[sentence,translation].filter(Boolean).join(' '));
    }
}
export function flatten(entry:Entry){
    return [
        entry.phonetics.map(p=>p.label+p.ipa).join('  '),entry.lemma,
        ...entry.meanings.flatMap(m=>[m.part?m.part+' '+m.text:m.text,m.example]),
        entry.lemmaMeaning,entry.forms,entry.tags
    ].filter(Boolean).join('\n');
}
export function decode(id:string,raw:string,query:string):Answer{
    if(!dictionary(id))return {text:raw};
    const entry:Entry={word:query,phonetics:[],meanings:[]};
    if(id==='local')local(raw,entry);
    else{
        // Inert fragments never enter the live DOM. Render all fields as text.
        const t=document.createElement('template');
        t.innerHTML=raw;
        const doc=t.content;
        for(const element of doc.querySelectorAll('script,style,noscript,svg,iframe'))element.remove();
        if(doc.querySelector('#b_captcha,.g-recaptcha,#challenge-form,.cf-turnstile')||/captcha|verify you are human|安全验证|just a moment/i.test(read(doc,'title')))throw '词典要求网页验证，请切换站点或改查离线词典';
        if(id==='bing_dict')bing(doc,entry);
        else cambridge(doc,entry);
    }
    if(!entry.meanings.length)throw (id==='bing_dict'?'必应未返回有效词条，可在设置切换站点':'未找到有效词条，请尝试原形或其他词典');
    return {text:flatten(entry),entry};
}
export function extract(id:string,raw:string,query='hello'){return decode(id,raw,query).text}
