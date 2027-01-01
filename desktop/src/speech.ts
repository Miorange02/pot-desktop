import {invoke} from '@tauri-apps/api/core';
import {writable} from 'svelte/store';
import type {Target} from './reader.ts';
import type {Preferences} from './preferences.ts';
import {locale,chunks} from './pronunciation.ts';
export type MediaOptions={languages:{tag:string;name:string}[];voices:{id:string;name:string;lang:string}[]};
export const playing=writable('');
export const speechError=writable('');
let current='',seq=0,release:(()=>void)|undefined;
let timer:ReturnType<typeof setTimeout>;
export function stop(){
    ++seq;
    release?.();
    release=undefined;
    current='';
    playing.set('');
    speechError.set('');
    clearTimeout(timer);
}
function audio(bytes:ArrayBuffer,type:string,volume:number){
    return new Promise<void>((resolve,reject)=>{
        const url=URL.createObjectURL(new Blob([bytes],{type}));
        const player=new Audio(url);
        player.volume=volume;
        let done=false;
        function end(error?:string){
            if(done)return;
            done=true;
            player.onended=player.onerror=null;
            player.pause();
            URL.revokeObjectURL(url);
            release=undefined;
            if(error)reject(error);else resolve();
        }
        release=()=>end();
        player.onended=()=>end();
        player.onerror=()=>end('无法解码语音，请检查音频格式');
        player.play().catch(()=>end('播放受限，请点击喇叭重试'));
    });
}
function browser(text:string,lang:string,voiceId:string,p:Preferences){
    const engine=window.speechSynthesis;
    if(!engine)throw '当前系统没有浏览器朗读服务';
    const list=engine.getVoices().filter(v=>p.network!=='offline'||v.localService);
    const voice=list.find(v=>v.voiceURI===voiceId)||list.find(v=>v.lang===lang)||list.find(v=>v.lang.split('-')[0]===lang.split('-')[0]);
    if(!voice&&(p.network==='offline'||list.length>0))throw '没有匹配的语音，请安装对应语言包';
    return new Promise<void>((resolve,reject)=>{
        const u=new SpeechSynthesisUtterance(text);
        if(voice)u.voice=voice;
        u.lang=lang;u.rate=p.rate;u.volume=p.volume;
        u.onend=()=>resolve();
        u.onerror=()=>reject('浏览器朗读失败，请换用 Windows 系统语音');
        release=()=>{u.onend=u.onerror=null;engine.cancel();resolve()};
        engine.speak(u);
    })
}
export async function play(id:string,text:string,language:Target|'auto',p:Preferences,accent?:string){
    const toggle=current===id;
    stop();
    if(toggle||!text.trim())return;
    const alive=seq;
    const lang=locale(text,language,p,accent);
    const engine=p.speechMode;
    const voice=p.voices[engine+'-'+lang]||'';
    current=id;
    playing.set(id);
    try{
        if(engine==='custom'&&!p.speech)throw '请先配置发音服务';
        if(engine==='plugin'&&!p.configs[p.speechPlugin]?.manifest)throw '请先安装发音插件';
        if((engine==='custom'||engine==='plugin')&&p.network==='offline')throw '仅离线模式下无法使用在线发音';
        for(const part of chunks(text)){
            if(alive!==seq)return;
            if(engine==='web')await browser(part,lang,voice,p);
            else {
                const config=engine==='plugin'?{...p.configs[p.speechPlugin],plugin:p.speechPlugin,network:p.network}:engine==='custom'?{...p.speech,network:p.network}:null;
                const data=await invoke<ArrayBuffer>('synthesize',{text:part,lang,rate:p.rate,voice,config});
                if(alive!==seq)return;
                const kind=String.fromCharCode(...new Uint8Array(data,0,Math.min(4,data.byteLength)));
                await audio(data,kind==='RIFF'?'audio/wav':kind==='OggS'?'audio/ogg':'audio/mpeg',p.volume);
            }
        }
    }catch(e){
        if(alive!==seq)return;
        speechError.set(String(e));
        timer=setTimeout(()=>speechError.set(''),6000);
    }finally{
        if(alive===seq){release=undefined;current='';playing.set('')}
    }
}
