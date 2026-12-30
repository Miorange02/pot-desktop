<script lang="ts">
    import { invoke } from '@tauri-apps/api/core';
    import { getCurrentWindow } from '@tauri-apps/api/window';
    import { onMount, tick } from 'svelte';
    import { ArrowRight, CornerDownLeft, Pin, PinOff, Settings2, X, Eraser } from '@lucide/svelte';
    import ServiceCard from './Card.svelte';
    import { destination, languages, Reader, type Card, type Provider, type Target } from './reader';

    const win = getCurrentWindow();
    function session(provider: Provider) {
        return new Reader(
            (id) => invoke('begin_query', { id, provider }),
            (id, req) => invoke('translate', { id, ...req })
        );
    }
    const readers = { bing: session('bing'), ollama: session('ollama') };
    const providers: Provider[] = ['bing', 'ollama'];
    let enabled = $state<Record<Provider, boolean>>({
        bing: localStorage.bing !== 'false',
        ollama: localStorage.ollama === 'true',
    });
    let model: string = $state(localStorage.model || 'qwen2.5:3b');
    let text = $state('');
    let manual = $state<Target>();
    let target = $derived(destination(text, manual));
    let cards = $state<Card[]>([]);
    let settings = $state(false);
    let pinned = $state(false);
    let input: HTMLTextAreaElement;
    let notice = $state('');
    let idle: ReturnType<typeof setTimeout>;
    let blur: ReturnType<typeof setTimeout>;
    let epoch = 0;

    function stop() {
        epoch++;
        cards = [];
        notice = '';
        for (const p of providers) readers[p].cancel();
    }

    function enable(provider: Provider, value: boolean) {
        if (!value) readers[provider].cancel();
        enabled[provider] = value;
        localStorage[provider] = String(value);
        cards = cards.filter((c) => c.provider !== provider);
        if (!providers.some((p) => enabled[p])) settings = true;
    }

    async function submit(only?: Provider) {
        const revision = ++epoch;
        const active = providers.filter((p) => enabled[p] && (!only || only === p));
        notice = '';
        if (!active.length) {
            settings = true;
            return;
        }
        if (!text.trim()) {
            stop();
            input.focus();
            return;
        }
        const requests = active.map((provider) => ({
            provider,
            text,
            target,
            model: provider === 'ollama' ? model.trim() : '',
        }));
        cards = only
            ? cards.map((c) => (c.provider === only ? { provider: only } : c))
            : active.map((provider) => ({ provider }));
        try {
            await Promise.all(
                requests.map((req) =>
                    readers[req.provider].run(
                        [req],
                        (card) => {
                            cards = cards.map((old) => (old.provider === card.provider ? card : old));
                        },
                        !!only
                    )
                )
            );
        } catch {
            if (epoch === revision) notice = '无法启动翻译，请重新打开窗口';
        }
    }

    async function hide() {
        clearTimeout(blur);
        clearTimeout(idle);
        stop();
        text = '';
        manual = undefined;
        settings = false;
        if (pinned) {
            pinned = false;
            await win.setAlwaysOnTop(false);
        }
        await win.hide();
        idle = setTimeout(() => win.destroy(), 180000);
    }

    async function receive() {
        const selection = await invoke<string | null>('take_selection');
        if (selection === null) return;
        clearTimeout(idle);
        clearTimeout(blur);
        settings = false;
        manual = undefined;
        text = selection;
        if (text) void submit();
        else stop();
        await tick();
        await win.show();
        await win.setFocus();
        if (!text) input.focus();
        document.querySelector('main')?.scrollTo(0, 0);
    }

    onMount(() => {
        const ready = win.listen('selection-ready', receive);
        const focus = win.onFocusChanged(({ payload }) => {
            clearTimeout(blur);
            if (!payload && !pinned)
                blur = setTimeout(() => {
                    if (!pinned) void hide();
                }, 150);
        });
        void ready.then(receive);
        return () => {
            clearTimeout(idle);
            clearTimeout(blur);
            void ready.then((off) => off());
            void focus.then((off) => off());
        };
    });
</script>

<svelte:window
    onkeydown={(event) => {
        if (event.key === 'Escape') void hide();
    }}
/>
<header
    class="bar"
    data-tauri-drag-region
>
    <span
        class="brand"
        data-tauri-drag-region>Mio</span
    >
    <span
        class="grow"
        data-tauri-drag-region
    ></span>
    <button
        title="翻译服务"
        aria-pressed={settings}
        onclick={() => (settings = !settings)}><Settings2 /></button
    >
    <button
        title={pinned ? '取消置顶' : '置顶'}
        aria-pressed={pinned}
        onclick={async () => {
            await win.setAlwaysOnTop(!pinned);
            pinned = !pinned;
        }}
        >{#if pinned}<PinOff />{:else}<Pin />{/if}</button
    >
    <button
        title="关闭窗口"
        onclick={hide}><X /></button
    >
</header>
<main>
    {#if settings}
        <section class="options">
            <header>
                <strong>翻译服务</strong><span class="grow"></span><button onclick={() => (settings = false)}
                    ><X />完成</button
                >
            </header>
            <small>按下翻译快捷键或回车时，原文会并行发送给已启用的服务。</small>
            {#each providers as p}
                <label
                    ><input
                        type="checkbox"
                        checked={enabled[p]}
                        onchange={(e) => enable(p, e.currentTarget.checked)}
                    />
                    {p === 'bing' ? 'Bing · 在线' : 'Ollama · 本机'}</label
                >
            {/each}
            {#if enabled.ollama}
                <label
                    >模型<input
                        class="model"
                        bind:value={model}
                        oninput={(e) => (localStorage.model = e.currentTarget.value)}
                    /></label
                >
                <small>填写本机 Ollama 已安装的模型名，使用 127.0.0.1:11434。</small>
            {/if}
            {#if !enabled.bing && !enabled.ollama}<p class="error">请启用至少一个服务</p>{/if}
        </section>
    {/if}
    <section class="source">
        <textarea
            bind:this={input}
            bind:value={text}
            placeholder="输入或粘贴原文，按 Enter 翻译"
            aria-label="原文"
            maxlength="16000"
            rows="3"
            oninput={() => {
                if (cards.length) stop();
            }}
            onkeydown={(e) => {
                if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
                    e.preventDefault();
                    void submit();
                }
            }}
        ></textarea>
        <header>
            <button
                title="清空"
                onclick={() => {
                    text = '';
                    manual = undefined;
                    stop();
                    input.focus();
                }}><Eraser /></button
            >
            <span class="grow"></span>
            <button
                class="primary"
                disabled={!text.trim()}
                onclick={() => submit()}>翻译<CornerDownLeft /></button
            >
        </header>
    </section>
    <section class="languages">
        <span>自动检测</span><ArrowRight size={16} />
        <select
            aria-label="目标语言"
            value={target}
            onchange={(e) => {
                manual = e.currentTarget.value as Target;
                if (text.trim()) void submit();
            }}
        >
            {#each Object.entries(languages) as [code, name]}<option value={code}>{name}</option>{/each}
        </select>
    </section>
    {#if notice}<p class="error">{notice}</p>{/if}
    {#each cards as card (card)}
        <ServiceCard
            {card}
            close={() => enable(card.provider, false)}
            retry={() => submit(card.provider)}
        />
    {/each}
    {#if !text && !settings}<footer>Alt + Q 划词翻译　 · 　Alt + W 输入翻译</footer>{/if}
</main>
