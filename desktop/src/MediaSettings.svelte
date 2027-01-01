<script lang="ts">
    import { Scan, TextCursorInput } from '@lucide/svelte';
    import { onMount } from 'svelte';
    import { invoke } from '@tauri-apps/api/core';
    import { save, type Preferences } from './preferences';
    import { languages, type Target } from './reader';
    import { plugins, extension, serviceName } from './services';
    import { locale } from './pronunciation';
    import { stop, type MediaOptions } from './speech';
    import Remote from './Remote.svelte';
    import Speak from './Speak.svelte';
    let { prefs, speech }: { prefs: Preferences; speech: boolean } = $props();
    let options = $state<MediaOptions>({ languages: [], voices: [] });
    let web = $state<MediaOptions['voices']>([]);
    let failed = $state('');
    let provider = $state('system');
    let loading = $state(true);
    let lang = $state<Target>('en');
    let sample = $state('Reading is a pleasure.');
    let tag = $derived(locale(sample, lang, prefs));
    let voiceKey = $derived(provider + '-' + tag);
    let voices = $derived(
        (provider === 'web' ? web : options.voices).filter((v) => v.lang.split('-')[0] === tag.split('-')[0])
    );
    let choices = $derived(plugins(prefs.configs, speech ? 'tts' : 'recognize'));
    let saved = $derived(speech ? prefs.speechMode : prefs.extractionMode);
    const persist = () => {
        stop();
        queueMicrotask(() => save(prefs));
    };
    function change(e: Event) {
        provider = (e.target as HTMLSelectElement).value;
        if (provider === 'custom') {
            stop();
            return;
        }
        if (extension(provider)) {
            if (speech) {
                prefs.speechPlugin = provider;
                prefs.speechMode = 'plugin';
            } else {
                prefs.ocrPlugin = provider;
                prefs.extractionMode = 'plugin';
                prefs.pluginLanguage = Object.keys(prefs.configs[provider].manifest?.language ?? {})[0] || 'auto';
            }
            persist();
            return;
        }
        if (speech) prefs.speechMode = provider === 'web' ? 'web' : 'system';
        else prefs.extractionMode = 'system';
        persist();
    }
    function webVoices() {
        web = (window.speechSynthesis?.getVoices() || [])
            .filter((v) => prefs.network !== 'offline' || v.localService)
            .map((v) => ({ id: v.voiceURI, name: v.name, lang: v.lang }));
    }
    onMount(() => {
        provider = saved === 'plugin' ? (speech ? prefs.speechPlugin : prefs.ocrPlugin) : saved;
        webVoices();
        window.speechSynthesis?.addEventListener('voiceschanged', webVoices);
        void invoke<MediaOptions>('media_options')
            .then((v) => {
                options = v;
            })
            .catch((e) => (failed = String(e)))
            .finally(() => (loading = false));
        return () => {
            window.speechSynthesis?.removeEventListener('voiceschanged', webVoices);
            stop();
        };
    });
</script>

<section>
    <h2>{speech ? '朗读服务' : '识别服务'}</h2>
    <label
        >{speech ? '发音引擎' : '文字提取引擎'}
        <select
            value={provider}
            onchange={change}
        >
            <option value="system">{speech ? 'Windows 系统语音' : 'Windows OCR'} · 本机</option>
            {#if speech}<option value="web">浏览器语音</option>{/if}
            <option value="custom">自定义接口</option>
            {#each choices as id}<option value={id}>插件 · {serviceName(id, prefs.configs)}</option>{/each}
        </select>
    </label>
    {#if provider === 'custom'}
        {#if saved !== provider}<p>保存后生效。当前仍使用{saved === 'web' ? '浏览器' : 'Windows'}服务。</p>{/if}
        <Remote
            {prefs}
            provider={speech ? 'speech' : 'vision'}
            done={() => (provider = 'system')}
        />
    {:else if extension(provider)}
        <p>
            {prefs.configs[provider].url
                ? '将向 ' + prefs.configs[provider].url + ' 发送' + (speech ? '朗读文本' : '框选的图片') + '。'
                : '未授权联网。'} 可在服务设置中管理此插件。
        </p>
        {#if !speech}
            <label
                >插件识别语言<select
                    bind:value={prefs.pluginLanguage}
                    onchange={persist}
                >
                    {#each Object.entries(prefs.configs[provider].manifest?.language ?? {}) as [key, v]}<option
                            value={key}>{key === 'auto' ? '自动' : key} · {v}</option
                        >{/each}
                </select></label
            >
        {/if}
    {:else if !speech}
        <label
            >识别语言
            <select
                bind:value={prefs.ocrLanguage}
                onchange={persist}
            >
                <option value="auto">跟随 Windows 语言偏好</option>
                {#if prefs.ocrLanguage !== 'auto' && !options.languages.some((l) => l.tag === prefs.ocrLanguage)}
                    <option value={prefs.ocrLanguage}>{prefs.ocrLanguage} · 未安装</option>
                {/if}
                {#each options.languages as l}<option value={l.tag}>{l.name} · {l.tag}</option>{/each}
            </select>
        </label>
        <p>
            {loading
                ? '正在读取系统语言…'
                : options.languages.length
                  ? '本机可识别 ' + options.languages.length + ' 种语言。'
                  : '未检测到 OCR 语言包。'}可在 Windows 设置的「时间和语言」中安装相应的语言包。
        </p>
    {:else}
        <label
            >默认英文口音
            <select
                bind:value={prefs.accent}
                onchange={persist}
            >
                <option value="en-US">美式英语</option><option value="en-GB">英式英语</option>
            </select>
        </label>
        <label
            >设置哪种语言的声音
            <select
                bind:value={lang}
                onchange={(e) => {
                    stop();
                    const code = e.currentTarget.value;
                    sample =
                        code === 'en'
                            ? 'Reading is a pleasure.'
                            : code.startsWith('zh')
                              ? '阅读是一种乐趣。'
                              : code === 'ja'
                                ? '読書は楽しい。'
                                : code === 'ko'
                                  ? '독서는 즐거워요.'
                                  : '';
                }}
            >
                {#each Object.entries(languages) as [code, label]}
                    <option value={code}>{label}</option>
                {/each}
            </select>
        </label>
        <label
            >音色 · {tag}
            <select
                value={prefs.voices[voiceKey] || ''}
                onchange={(e) => {
                    prefs.voices[voiceKey] = e.currentTarget.value;
                    persist();
                }}
            >
                <option value="">自动匹配</option>
                {#each voices as v}<option value={v.id}>{v.name} · {v.lang}</option>{/each}
            </select>
        </label>
        {#if provider === 'web'}<p>浏览器语音可能使用在线服务。仅离线模式只列出本地语音。</p>{/if}
        {#if !loading}
            <p>
                {!voices.length
                    ? '未发现该语言的声音，请在 Windows 语言选项中安装语音包。'
                    : !voices.some((v) => v.lang === tag) && tag.includes('-')
                      ? '该口音未安装。自动匹配时会使用同语言的其他口音。'
                      : '每种语言可单独选择音色，英式和美式分别保存。'}
            </p>
        {/if}
    {/if}
    {#if failed}<p class="error">{failed}</p>{/if}
</section>
{#if speech}
    <section>
        <h2>朗读偏好</h2>
        <label
            >自动朗读原文
            <select
                bind:value={prefs.pronounce}
                onchange={persist}
            >
                <option value="off">关闭</option><option value="word">仅单词</option><option value="short"
                    >单词和短语</option
                ><option value="all">每次翻译</option>
            </select>
        </label>
        {#if saved !== 'plugin'}<label
                >语速　{prefs.rate.toFixed(1)} ×
                <input
                    type="range"
                    min=".5"
                    max="2"
                    step=".1"
                    bind:value={prefs.rate}
                    onchange={persist}
                /></label
            >{/if}
        <label
            >音量　{Math.round(prefs.volume * 100)}%<input
                type="range"
                min="0"
                max="1"
                step=".05"
                bind:value={prefs.volume}
                onchange={persist}
            /></label
        >
        <div class="row">
            <input
                aria-label="试听文本"
                type="text"
                placeholder="输入要试听的内容"
                bind:value={sample}
                maxlength="500"
            />
            <Speak
                id="preview"
                title="试听已保存的声音"
                text={sample}
                {lang}
                {prefs}
                label="试听"
            />
        </div>
    </section>
{:else}
    <section>
        <h2 class="ocr-heading"><Scan size={17} />屏幕框选</h2>
        <div class="preview-row">
            <div
                class="sample"
                aria-hidden="true"
                style:--shade={prefs.shade}
            >
                <span>Reading is a pleasure.</span>
                <b>Enjoy reading.</b>
                <span>One page at a time.</span>
            </div>
            <div class="shade-control">
                <label for="shade">选区外变暗 <output for="shade">{Math.round(prefs.shade * 100)}%</output></label>
                <input
                    id="shade"
                    type="range"
                    min=".2"
                    max=".8"
                    step=".01"
                    bind:value={prefs.shade}
                    onchange={persist}
                />
                <p>松手识别，按 Esc 或单击右键取消。</p>
            </div>
        </div>
    </section>
    <section>
        <h2 class="ocr-heading"><TextCursorInput size={17} />识别结果</h2>
        <label
            >合并识别结果中的换行<input
                type="checkbox"
                bind:checked={prefs.mergeLines}
                onchange={persist}
            /></label
        >
        <label
            >去除汉字之间多余的空格<input
                type="checkbox"
                bind:checked={prefs.cleanHan}
                onchange={persist}
            /></label
        >
        <label
            >文字提取后自动复制到剪贴板<input
                type="checkbox"
                bind:checked={prefs.copyExtracted}
                onchange={persist}
            /></label
        >
        <p>文字提取后可先校对，按回车翻译。截图翻译会立即查询。两者均不保存截图。</p>
    </section>
{/if}

<style>
    .ocr-heading,
    .preview-row {
        display: flex;
        align-items: center;
        gap: 8px;
    }
    .ocr-heading :global(svg),
    output {
        color: var(--accent);
    }
    .preview-row {
        gap: 22px;
        margin: 2px 0 6px;
    }
    .sample {
        display: grid;
        justify-items: center;
        align-content: center;
        overflow: hidden;
        border-radius: 9px;
        background: #fff;
        color: #26354b;
        font:
            15px/26px Georgia,
            serif;
        width: 36%;
        min-height: 96px;
        white-space: nowrap;
    }
    .sample b {
        font-weight: normal;
        border-radius: 2px;
        box-shadow:
            0 0 0 1px #479bff,
            0 0 0 180px rgb(8 16 32 / var(--shade));
        padding: 0 10px;
    }
    .shade-control {
        flex: 1;
        min-width: 0;
    }
    .shade-control label {
        min-height: 30px;
    }
    .shade-control input {
        width: 100%;
        margin: 7px 0 0;
    }
    .shade-control p {
        margin: 2px 0;
    }
    .row input {
        min-width: 0;
        flex: 1;
    }
</style>
