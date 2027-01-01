<script lang="ts">
    import {invoke} from '@tauri-apps/api/core';
    import {onMount} from 'svelte';
    import {RefreshCw,Check,AlertCircle} from '@lucide/svelte';
    import {probes,probeConfig,probeTypes,readProbe,runQueue,type Check as Probe} from './diagnostics';
    import {save,type Preferences} from './preferences';
    import {catalog,logo,sites,type Config} from './services';
    let {prefs}:{prefs:Preferences}=$props();
    let mode=$state('system'),url=$state(''),message=$state(''),error=$state(''),busy=$state(false);
    let checks=$state<Record<string,Probe[]>>({});
    let selected=$state<Record<string,string>>({});
    let stopped=false;
    const current=(id:string)=>prefs.configs[id]?.site||'';
    const site=(id:string)=>selected[id]??current(id);
    function choose(id:string,next:string){
        selected[id]=next;
        delete checks[id];
        message=error='';
    }
    function verified(id:string){
        return checks[id]?.length===probeTypes(id).length&&checks[id].every(item=>item.state==='ok');
    }
    function useSite(id:string){
        if(busy||dirty||offline||!verified(id)||!sites[id]?.[site(id)])return;
        const value:Config={...prefs.configs[id],site:site(id)};
        if(!value.site)delete value.site;
        try{
            const configs={...prefs.configs,[id]:value};
            save({...prefs,configs});
            prefs.configs=configs;
            message=catalog[id].name+'已保存站点 · '+sites[id][site(id)]+(prefs.enabled.includes(id)?'':'，仍未启用');
        }catch{error='保存失败，请检查本机存储空间'}
    }
    let network=$derived(mode==='proxy'?url.trim():mode);
    let dirty=$derived(network!==prefs.network);
    let offline=$derived(prefs.network==='offline');
    let done=$derived(Object.values(checks).flat().filter(c=>c.state!=='busy'));
    let ok=$derived(done.filter(c=>c.state==='ok').length);
    onMount(()=>{
        if(['system','direct','offline'].includes(prefs.network)) mode=prefs.network;
        else {mode='proxy';url=prefs.network}
        return ()=>stopped=true;
    });
    async function apply(){
        if(busy)return;
        busy=true;
        error=message='';
        try{
            if(mode==='proxy'&&!/^(https?|socks5h?):\/\//i.test(network))throw '请填写完整的 HTTP 或 SOCKS5 代理地址';
            await invoke('validate_network',{setting:network});
            prefs.network=network;
            save(prefs);
            checks={};
            message='网络设置已生效';
        }catch(e){error=String(e)}
        finally{busy=false}
    }
    async function run(id?:string){
        if(busy||dirty)return;
        message=error='';
        busy=true;
        if(!id)checks={};
        const ids=(id?[id]:probes).filter(p=>!offline||catalog[p].offline);
        try{
            await runQueue(ids,async p=>{
                checks[p]=[];
                for(const sample of probeTypes(p)){
                    if(stopped)return;
                    checks[p][sample]={state:'busy',message:'检测中',ms:0};
                    const start=performance.now();
                    const ms=()=>Math.round(performance.now()-start);
                    try{
                        const raw=await invoke<string>('test_service',{provider:p,config:{...probeConfig(p,prefs.configs,prefs.network),site:site(p)},key:'',sentence:sample===1});
                        const message=readProbe(p,raw,sample);
                        checks[p][sample]={state:'ok',message,ms:ms()};
                    }catch(e){checks[p][sample]={state:'failed',message:String(e),ms:ms()}}
                }
            },()=>stopped);
        }finally{busy=false}
    }
</script>
<section>
    <h2>网络连接</h2>
    <label>连接方式<select disabled={busy} bind:value={mode} onchange={()=>message=error=''}>
        <option value="system">使用系统代理</option><option value="direct">直连</option>
        <option value="proxy">手动设置代理</option><option value="offline">仅离线</option>
    </select></label>
    {#if mode==='proxy'}
        <label>代理地址<input disabled={busy} type="text" bind:value={url} placeholder="socks5h://127.0.0.1:1080"/></label>
        <p>支持 HTTP、HTTPS、SOCKS5 和 SOCKS5H。仅填写主机和端口，不含密码。</p>
    {:else if mode==='offline'}<p>只使用已启用的离线英汉词典、Windows 文字提取和本地语音。在线接口不会发起新请求。</p>
    {:else}<p>用于翻译、词典和自定义提取与发音服务。浏览器语音由系统控制。</p>{/if}
    {#if dirty}<div class="actions"><button class="primary" onclick={apply} disabled={busy}>应用网络设置</button></div>{/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if message}<p class="ok" role="status">{message}</p>{/if}
</section>
<section>
    <div class="row">
        <h2>免密钥服务检测</h2>
        <span class="grow"></span>
        <button class="primary" disabled={busy||dirty} onclick={()=>run()}>{busy?'检测中…':offline?'检测离线词典':'检测全部'}</button>
    </div>
    <p>仅用固定的 hello 和 Reading is a pleasure. 验证中文结果。词典只查单词。谷歌和必应词典可切换站点试测，通过后点「保存站点」才生效。不会上传你的原文或密钥。</p>
    {#if done.length}<p class="ok" role="status">已完成 {done.length} 项 · 通过 {ok} 项 · 失败 {done.length-ok} 项</p>{/if}
    {#each probes as id}
        <div class="test">
            <img src={logo(id)} alt=""/>
            <div>{catalog[id].name}
                {#if catalog[id].offline}<small>本机</small>{/if}
                {#if sites[id]}
                    <select class="site" aria-label={catalog[id].name+'检测站点'} value={site(id)} disabled={busy||dirty||offline} onchange={e=>choose(id,e.currentTarget.value)}>
                        {#each Object.entries(sites[id]) as [value,host]}<option {value}>{host}{value===current(id)?' · 当前':''}</option>{/each}
                    </select>
                    {#if site(id)!==current(id)&&verified(id)}
                        <button class="soft" disabled={busy||dirty||offline} onclick={()=>useSite(id)}>保存站点</button>
                    {/if}
                {/if}
                {#each checks[id]??[] as c,i}
                    <div class={['check',{ok:c.state==='ok',error:c.state==='failed'}]}>
                        {#if c.state==='busy'}<span class="spinner"></span>{:else if c.state==='ok'}<Check size={14}/>{:else}<AlertCircle size={14}/>{/if}
                        <span>{i?'句子':'单词'}{c.state!=='busy'?' · '+c.ms+' ms':''}　{c.message}</span>
                    </div>
                {/each}
            </div>
            <button disabled={busy||dirty||(offline&&!catalog[id].offline)} title={'检测'+catalog[id].name} onclick={()=>run(id)}>
                {#if offline&&!catalog[id].offline}已跳过{:else if checks[id]}<RefreshCw/>重试{:else}检测{/if}
            </button>
        </div>
    {/each}
</section>
<style>
    .test {display:grid;grid-template-columns:22px minmax(0,1fr) auto;gap:12px;align-items:center;border-top:1px solid var(--line);padding:9px 0;font-size:14px}
    .test img {width:22px;height:22px;object-fit:contain}
    .test small{margin-left:8px}
    .test .site{margin:3px 6px;font-size:12px;width:auto;max-width:100%;padding:2px 4px;min-height:24px}
    .check {display:flex;align-items:center;gap:5px;font-size:13px;padding-top:4px; overflow-wrap:anywhere}
    .check :global(svg){flex-shrink:0}
</style>
