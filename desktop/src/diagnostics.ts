import {extract} from './dictionary.ts';
import {catalog,defaults,type Config} from './services.ts';
import {dictionary} from './routing.ts';
export const probes=Object.keys(catalog).filter(id=>catalog[id].free);
export const samples=['hello','Reading is a pleasure.'];
export type Check={state:'busy'|'ok'|'failed'; message:string;ms:number};
export const probeConfig=(id:string,configs:Record<string,Config>,network:string)=>({...defaults(id),site:configs[id]?.site,network});
export const probeTypes=(id:string)=>dictionary(id)?[0]:[0,1];
export function readProbe(id:string,response:string,sample=0){
    const value=extract(id,response,samples[sample]).trim();
    if(!value||value.toLowerCase()===samples[sample].toLowerCase()||!/\p{Script=Han}/u.test(value))throw '没有收到有效的中文释义或译文';
    return value.replace(/\s+/g,' ').slice(0,95);
}
export async function runQueue<T>(items:T[],call:(id:T)=>Promise<void>,cancelled:()=>boolean,limit=3){
    let next=0;
    const worker=async()=>{while(next<items.length&&!cancelled())await call(items[next++])};
    await Promise.all(Array.from({length:Math.min(items.length,limit)},worker));
}
