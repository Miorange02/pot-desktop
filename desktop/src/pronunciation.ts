import type {Preferences} from './preferences.ts';
import type {Target} from './reader.ts';
import {guess} from './preferences.ts';
import type {Scene} from './routing.ts';
const tags:Partial<Record<Target,string>>={'zh-Hans':'zh-CN','zh-Hant':'zh-TW',ja:'ja-JP',ko:'ko-KR',fr:'fr-FR',de:'de-DE',ru:'ru-RU',es:'es-ES',pt:'pt-BR',it:'it-IT',ar:'ar-SA',hi:'hi-IN'};
export function locale(text:string,lang:Target|'auto',p:Pick<Preferences,'accent'>,accent?:string){
    const l=lang==='auto'?guess(text):lang;
    return l==='en'?accent||p.accent:tags[l]||l;
}
export function autoSpeak(mode:Preferences['pronounce'],scene:Scene){
    return mode==='all'||(mode==='short'&&scene!=='sentence')||(mode==='word'&&scene==='word');
}
export function chunks(text:string){
    const parts:string[]=[];
    let rest=text.trim();
    while(rest.length>500){
        const near=rest.slice(0,500);
        let cut=near.search(/[。！？.!?\n][^。！？.!?\n]*$/u)+1;
        if(cut<250)cut=near.lastIndexOf(' ')+1;
        if(cut<250)cut=/[\uD800-\uDBFF]$/.test(near)?499:500;
        parts.push(rest.slice(0,cut).trim());
        rest=rest.slice(cut).trimStart();
    }
    if(rest)parts.push(rest);
    return parts.filter(Boolean);
}
