<script lang="ts">
    import {invoke} from '@tauri-apps/api/core';
    import {save,type Preferences,type Remote} from './preferences';
    import {onMount} from 'svelte';
    let {prefs,provider,done}:{prefs:Preferences;provider:'vision'|'speech';done:()=>void}=$props();
    let draft=$state<Remote>({url:'',model:''});
    let speech=$derived(provider==='speech');
    let token=$state(''),clear=$state(false),problem=$state(''),notice=$state(''),busy=$state(false);
    onMount(()=>{
        draft={...(prefs[provider]??(speech?{url:'https://api.openai.com/v1/audio/speech',model:'gpt-4o-mini-tts',voice:'alloy'}:{url:'https://api.openai.com/v1/chat/completions',model:'gpt-4.1-mini',prompt:''}))};
    })
    async function persist(remove=false){
        if(busy)return;
        problem=notice='';
        busy=true;
        try{
            const config={...draft,url:draft.url.trim(),model:draft.model.trim(),hasKey:!!token.trim()||!!draft.hasKey&&!clear};
            if(!remove&&speech&&!config.voice?.trim())throw '请输入音色名称';
            await invoke('account',{action:remove?'delete':'save',provider,config,key:remove?null:token.trim()});
            prefs[provider]=remove?undefined:config;
            const next=remove?'system':'custom';
            if(speech)prefs.speechMode=next;else prefs.extractionMode=next;
            save(prefs);
            token='';
            clear=false;
            draft=config;
            if(remove)done();
            else notice='已保存并启用自定义服务';
        }catch(e){problem=String(e)}
        finally{busy=false}
    }
</script>
<fieldset disabled={busy} oninput={()=>{problem=notice=''}}>
    <p>兼容 OpenAI {speech?'Audio Speech 接口，需返回 MP3 音频':'Chat Completions 的图像输入'}。保存并启用后，{speech?'要朗读的文字':'框选的图片'}会发送到该地址，可能产生费用。</p>
    <label>完整接口地址<input type="text" bind:value={draft.url} spellcheck="false"/></label>
    <label>模型<input type="text" bind:value={draft.model}/></label>
    {#if speech}
        <label>音色<input type="text" bind:value={draft.voice}/></label>
    {:else}
        <label>识别提示词<textarea rows="3" placeholder="按原文语言提取文字，保留换行，不翻译" bind:value={draft.prompt}></textarea></label>
    {/if}
    <label>API Key<input type="password" bind:value={token} autocomplete="off" placeholder={draft.hasKey&&!clear?'已保存，留空以沿用':'可选'}/></label>
    {#if draft.hasKey&&!token}<label>清除已保存的密钥<input type="checkbox" bind:checked={clear}/></label>{/if}
    <p>仅密钥存于本机 Windows 凭据管理器。更换地址需要重新填写。使用 HTTPS，本机支持 HTTP。</p>
    {#if problem}<p class="error" role="alert">{problem}</p>{/if}
    {#if notice}<p class="ok" role="status">{notice}</p>{/if}
    <div class="actions">
        {#if prefs[provider]}<button class="error" onclick={()=>{if(confirm('删除该自定义服务与密钥，恢复本机服务？'))void persist(true)}}>删除配置</button>{/if}
        <button class="primary" onclick={()=>persist()}>保存并启用</button>
    </div>
</fieldset>
