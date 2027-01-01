<script lang="ts">
    import {onMount} from 'svelte';
    import {invoke} from '@tauri-apps/api/core';
    import {ArrowLeft,Trash2,Puzzle} from '@lucide/svelte';
    import {save,type Preferences} from './preferences';
    import {pluginNames,type Config,type Manifest} from './services';
    import {scopes} from './routing';
    let {prefs,file,provider,done}:{prefs:Preferences;file?:File;provider?:string;done:()=>void}=$props();
    let id=$state(''),draft=$state<Config>({});
    let manifest=$derived(draft.manifest);
    let archive:string|null=null;
    let values=$state<Record<string,string>>({});
    let problem=$state(''),busy=$state(true),notice=$state('');
    let clear=$state(false);
    onMount(()=>{
        void prepare();
    });
    async function prepare(){
        try{
            if(provider){id=provider;draft={...prefs.configs[provider]};return}
            if(!file||!file.name.toLowerCase().endsWith('.potext')||file.size>1024*1024)throw '选择一个不超过 1 MB 的 .potext 文件';
            const raw=new Uint8Array(await file.arrayBuffer());
            let str='';
            for(let i=0;i<raw.length;i+=8192)str+=String.fromCharCode(...raw.subarray(i,i+8192));
            archive=btoa(str);
            const data=await invoke<{id:string;manifest:Manifest;digest:string}>('inspect_extension',{archive});
            id=data.id;
            draft={name:data.manifest.name,manifest:data.manifest,digest:data.digest,url:'',scope:'manual'};
            for(const f of data.manifest.needs)if(f.options)values[f.key]=Object.keys(f.options)[0]||'';
        }catch(e){problem=String(e)}
        finally{busy=false}
    }
    async function run(action:'save'|'delete'|'test'){
        if(busy||!manifest)return;
        problem=notice='';
        busy=true;
        try{
            if(action==='delete'){
                if(!confirm('移除该插件包和插件参数？已收藏的词条继续保留。'))return;
                await invoke('account',{provider:id,config:{},key:null,action});
                prefs.order=prefs.order.filter(p=>p!==id);
                prefs.enabled=prefs.enabled.filter(p=>p!==id);
                delete prefs.configs[id];
                for(const c of Object.values(prefs.configs))if(c.after===id){delete c.after;c.scope='manual'}
                if(prefs.ocrPlugin===id){prefs.ocrPlugin='';prefs.pluginLanguage='auto';if(prefs.extractionMode==='plugin')prefs.extractionMode='system'}
                if(prefs.speechPlugin===id){prefs.speechPlugin='';if(prefs.speechMode==='plugin')prefs.speechMode='system'}
            }else if(action==='test'){
                const answer=await invoke<string>('test_service',{provider:id,key:'',sentence:false,config:{...prefs.configs[id],network:prefs.network}});
                notice='测试成功 · '+answer.slice(0,120);
                return;
            }else{
                const edited=Object.values(values).some(v=>v.trim());
                const config={...draft,url:draft.url?.trim()||'',name:draft.name?.trim()||manifest.name,hasKey:!clear&&(edited||!!draft.hasKey),revision:Date.now()};
                await invoke('save_extension',{provider:id,archive,config,values:!clear&&edited?values:{}});
                prefs.configs[id]=config;
                if(!provider&&manifest.kind==='translate'){
                    prefs.order.push(id);
                    prefs.enabled.push(id);
                }
            }
            save(prefs);
            done();
        }catch(e){problem=String(e)}
        finally{busy=false}
    }
</script>
<section>
    <div class="row">
        <button title="返回服务列表" disabled={busy} onclick={done}><ArrowLeft/></button>
        <Puzzle size={20}/><h2>{manifest?pluginNames[manifest.kind]:''}插件</h2><span class="grow"></span>
        {#if provider}<button class="error" disabled={busy} onclick={()=>run('delete')}><Trash2/>移除插件</button>{/if}
    </div>
    {#if manifest}
        <fieldset disabled={busy}>
            <label>名称<input type="text" bind:value={draft.name} maxlength="60"/></label>
            <label>允许访问的站点<input type="text" bind:value={draft.url} placeholder="https://example.com" spellcheck="false"/></label>
            <p>只安装信任的插件。允许一个 HTTPS 站点，本机可用 HTTP。留空禁止联网。执行时插件可读取本次输入和下方参数。仅离线模式会停用所有插件。</p>
            {#if manifest.kind==='translate'}
                <label>查询范围<select bind:value={draft.scope}>{#each Object.entries(scopes) as [k,v]}<option value={k}>{v}</option>{/each}</select></label>
            {:else if manifest.kind==='collection'}<p>安装后，在生词本手动选择要发送的词条。</p>
            {:else}<p>安装后，请在「{pluginNames[manifest.kind]}」中选择该插件才能使用。</p>{/if}
            {#if manifest.needs.length}
                <h2>插件参数</h2>
                {#each manifest.needs as need}
                    <label>{need.display}
                        {#if need.options}
                            <select bind:value={values[need.key]} disabled={clear}>
                                {#if provider}<option value={undefined}>使用原值</option>{/if}
                                {#each Object.entries(need.options) as [key,label]}<option value={key}>{label}</option>{/each}
                            </select>
                        {:else}
                            <input type={/api.?key|secret|token|pass|cookie|密码|密钥/i.test(need.display+need.key)?'password':'text'} disabled={clear} autocomplete="off" bind:value={values[need.key]}/>
                        {/if}
                    </label>
                {/each}
                {#if draft.hasKey}<label>清除已保存的参数<input type="checkbox" bind:checked={clear}/></label>{/if}
                <p>参数只存入 Windows 凭据管理器。全部留空沿用原配置。修改任一参数或站点时请重新填写整组参数。</p>
            {/if}
            <div class="actions">
                {#if provider&&manifest.kind==='translate'}<button class="soft" disabled={prefs.network==='offline'} onclick={()=>run('test')}>测试已保存的配置</button>{/if}
                <button class="primary" onclick={()=>run('save')}>{provider?'保存设置':'安装插件'}</button>
            </div>
        </fieldset>
    {/if}
    {#if problem}<p class="error" role="alert">{problem}</p>{/if}
    {#if notice}<p class="ok">{notice}</p>{/if}
</section>
