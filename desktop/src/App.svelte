<script lang="ts">
    import { Channel, invoke } from '@tauri-apps/api/core';
    import { getCurrentWindow } from '@tauri-apps/api/window';
    import { onMount, tick } from 'svelte';
    import {
        Pin,
        CircleX,
        Settings,
        Volume2,
        Copy,
        WrapText,
        Delete,
        Languages,
        ArrowRightLeft,
        Check,
    } from '@lucide/svelte';
    import { languages, Reader, type Card, type Target, type Provider } from './reader';
    import { chooseTarget, load, reorder, remember, toggle, speak, guess } from './preferences';
    import ServiceCard from './Card.svelte';

    import { extract } from './services';
    const win = getCurrentWindow();
    const sessions = new Map<string, Reader>();
    function session(p: string) {
        let reader = sessions.get(p);
        if (!reader) {
            reader = new Reader(
                (id) => invoke('begin_query', { id, provider: p }),
                async (id, req, onDelta) =>
                    extract(
                        p,
                        await invoke<string>('translate', { id, ...req, progress: new Channel<string>(onDelta) })
                    )
            );
            sessions.set(p, reader);
        }
        return reader;
    }
    let prefs = $state(load());
    let text = $state('');
    let source = $state<Target | 'auto'>('auto');
    let manual = $state<Target>();
    let target = $derived(manual ?? chooseTarget(prefs, text, source));
    let pinned = $state(false);
    let cards = $state<Partial<Record<Provider, Card>>>({});
    let info = $state('');
    let input: HTMLTextAreaElement;
    let idle: ReturnType<typeof setTimeout>, blur: ReturnType<typeof setTimeout>, live: ReturnType<typeof setTimeout>;
    let dragged: Provider | undefined;
    let copied = $state(false);

    function cancel() {
        clearTimeout(live);
        for (const p of Object.keys(cards)) sessions.get(p)?.cancel();
        cards = {};
        info = '';
    }
    function refresh() {
        const before = prefs;
        prefs = load();
        for (const [p, reader] of sessions) {
            if (!prefs.enabled.includes(p) || JSON.stringify(before.configs[p]) !== JSON.stringify(prefs.configs[p])) {
                reader.cancel();
                sessions.delete(p);
                delete cards[p];
            }
        }
    }
    function close(p: Provider) {
        toggle(prefs, p, false);
        refresh();
    }
    async function request(provider: Provider, original: string, from: Target | 'auto', to: Target, force = false) {
        cards[provider] = { provider, busy: true };
        const config = prefs.configs[provider] ?? {};
        try {
            await session(provider).run(
                [{ provider, text: original, source: from, target: to, config }],
                (card) => {
                    cards[provider] = { ...card, original };
                    if (!card.busy && card.result && prefs.history) {
                        try {
                            remember(original, card.result, provider);
                        } catch {
                            info = '本机存储空间不足，未保存历史';
                        }
                    }
                },
                force
            );
        } catch {
            cards[provider] = { provider, error: '请求失败，请重试' };
        }
    }
    function submit() {
        clearTimeout(live);
        info = '';
        if (!text.trim()) {
            cancel();
            input.focus();
            return;
        }
        for (const p of prefs.enabled) void request(p, text, source, target);
    }
    function edit() {
        cancel();
        if (prefs.live) live = setTimeout(submit, 650);
    }
    function swap() {
        const from = source === 'auto' ? guess(text) : source;
        const translated = prefs.order.map((p) => (cards[p]?.busy ? undefined : cards[p]?.result)).find(Boolean);
        source = target;
        manual = from;
        if (translated) text = translated;
        submit();
    }
    async function hide() {
        clearTimeout(idle);
        clearTimeout(blur);
        cancel();
        text = '';
        manual = undefined;
        source = 'auto';
        window.speechSynthesis?.cancel();
        if (pinned) {
            pinned = false;
            await win.setAlwaysOnTop(false);
        }
        await win.hide();
        idle = setTimeout(() => win.destroy(), 180000);
    }
    async function receive() {
        const selected = await invoke<{ text: string; translate: boolean; error?: string } | null>('take_selection');
        if (selected === null) return;
        clearTimeout(idle);
        clearTimeout(blur);
        refresh();
        manual = undefined;
        source = 'auto';
        text = selected.text;
        if (text && selected.translate) submit();
        else cancel();
        if (selected.error) info = selected.error;
        await tick();
        await win.show();
        await win.setFocus();
        if (!text) input.focus();
        document.querySelector('main')?.scrollTo(0, 0);
    }
    async function settings() {
        try {
            await invoke('open_settings');
        } catch {
            info = '无法打开偏好设置';
        }
    }
    $effect(() => {
        text;
        prefs.font;
        if (input) {
            input.style.height = '0';
            const inputHeight = Math.max(input.scrollHeight, 50);
            input.style.height = inputHeight + 'px';
        }
    });
    onMount(() => {
        const ready = win.listen('selection-ready', receive);
        const focus = win.onFocusChanged(({ payload }) => {
            clearTimeout(blur);
            if (!payload && !pinned && prefs.blur)
                blur = setTimeout(() => {
                    if (!pinned) void hide();
                }, 150);
        });
        void ready.then(receive);
        return () => {
            clearTimeout(idle);
            clearTimeout(blur);
            clearTimeout(live);
            void ready.then((f) => f());
            void focus.then((f) => f());
        };
    });
</script>

<svelte:window
    onstorage={(e) => {
        if (e.key === 'preferences') refresh();
    }}
    onkeydown={(e) => {
        if (e.key === 'Escape') void hide();
    }}
/>
<div
    class="reader"
    data-theme={prefs.theme}
    style:--size={prefs.font + 'px'}
>
    <header
        class="bar"
        data-tauri-drag-region
    >
        <button
            title={pinned ? '取消置顶' : '置顶'}
            aria-pressed={pinned}
            onclick={async () => {
                await win.setAlwaysOnTop(!pinned);
                pinned = !pinned;
            }}><Pin fill="currentColor" /></button
        >
        <div
            class="grow"
            data-tauri-drag-region
        ></div>
        <button
            title="偏好设置"
            onclick={settings}><Settings /></button
        >
        <button
            title="关闭窗口"
            onclick={hide}><CircleX /></button
        >
    </header>
    <main>
        <section class="source">
            <textarea
                bind:this={input}
                bind:value={text}
                aria-label="原文"
                placeholder="输入文本，按回车翻译"
                maxlength="16000"
                oninput={edit}
                onkeydown={(e) => {
                    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
                        e.preventDefault();
                        submit();
                    }
                }}
            ></textarea>
            <div class="tools">
                <button
                    title="朗读原文"
                    disabled={!text}
                    onclick={() => speak(text, source, prefs.rate)}><Volume2 /></button
                >
                <button
                    title="复制原文"
                    disabled={!text}
                    onclick={async () => {
                        try {
                            await navigator.clipboard.writeText(text);
                            copied = true;
                            setTimeout(() => (copied = false), 1200);
                        } catch {
                            info = '请手动复制';
                        }
                    }}
                    >{#if copied}<Check />{:else}<Copy />{/if}</button
                >
                <button
                    title="合并换行"
                    disabled={!text}
                    onclick={() => {
                        text = text.replace(/\s*\r?\n\s*/g, ' ');
                        edit();
                    }}><WrapText /></button
                >
                <button
                    title="清空"
                    onclick={() => {
                        cancel();
                        text = '';
                        manual = undefined;
                        input.focus();
                    }}><Delete /></button
                >
                {#if text.trim()}<span
                        class="badge"
                        title="本地推测的发音语言"><i></i>{languages[source === 'auto' ? guess(text) : source]}</span
                    >{/if}
                <span class="grow"></span>
                <button
                    class="primary"
                    disabled={!text.trim()}
                    onclick={submit}><Languages />翻译</button
                >
            </div>
        </section>
        <section class="language">
            <select
                aria-label="原文语言"
                value={source}
                onchange={(e) => {
                    source = e.currentTarget.value as Target | 'auto';
                    manual = undefined;
                    if (text.trim()) submit();
                }}
            >
                <option value="auto">自动检测</option>
                {#each Object.entries(languages) as [code, name]}<option value={code}>{name}</option>{/each}
            </select>
            <button
                title="交换语言"
                onclick={swap}><ArrowRightLeft /></button
            >
            <select
                aria-label="目标语言"
                value={target}
                onchange={(e) => {
                    manual = e.currentTarget.value as Target;
                    if (text.trim()) submit();
                }}
            >
                {#each Object.entries(languages) as [code, name]}<option value={code}>{name}</option>{/each}
            </select>
        </section>
        {#if info}<p class="error">{info}</p>{/if}
        {#each prefs.order.filter((p) => prefs.enabled.includes(p)) as p (p)}
            <ServiceCard
                original={cards[p]?.original ?? text}
                card={cards[p] ?? { provider: p }}
                {prefs}
                {target}
                close={() => close(p)}
                retry={() => request(p, text, source, target, true)}
                back={() => request(p, cards[p]!.result!, target, source === 'auto' ? guess(text) : source, true)}
                dragStart={() => (dragged = p)}
                drop={() => {
                    if (dragged) reorder(prefs, dragged, p);
                    dragged = undefined;
                }}
            />
        {:else}
            <button
                class="empty"
                onclick={settings}>＋ 在偏好设置中启用翻译服务</button
            >
        {/each}
    </main>
</div>
