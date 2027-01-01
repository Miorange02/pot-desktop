<script lang="ts">
    import { ChevronRight, GripVertical } from '@lucide/svelte';
    import { onDestroy } from 'svelte';
    import { serviceName, logo } from './services';
    import { reorder, toggle, type Preferences } from './preferences';
    import { scopes, dictionary } from './routing';

    let { prefs, edit }: { prefs: Preferences; edit: (id: string) => void } = $props();
    let list: HTMLDivElement;
    let drag = $state.raw<{
        id: string;
        pointer: number;
        offset: number;
        height: number;
        start: number;
        order: string[];
        pane: HTMLElement;
    }>();
    let delta = $state(0),
        target = $state(0),
        status = $state('');
    let frame = 0,
        y = 0;
    function scopeLabel(id: string) {
        const cfg = prefs.configs[id];
        if (cfg?.after) return '备用';
        return cfg?.scope && cfg.scope !== 'auto' ? scopes[cfg.scope] : dictionary(id) ? '单词和短语' : '全部';
    }
    function shift(index: number) {
        if (!drag) return 0;
        const { start, height } = drag;
        if (index === start) return delta;
        if (index > start && index <= target) return -height;
        if (index < start && index >= target) return height;
        return 0;
    }
    function cancel() {
        cancelAnimationFrame(frame);
        frame = 0;
        drag = undefined;
    }
    onDestroy(cancel);
    // A second window can change the order during a drag.
    $effect(() => {
        if (drag && drag.order !== prefs.order) cancel();
    });
    function place() {
        if (!drag) return;
        const { offset, start, height, order } = drag;
        const top = y - list.getBoundingClientRect().top - offset;
        const pos = Math.max(0, Math.min(top, (order.length - 1) * height));
        target = Math.round(pos / height);
        delta = pos - start * height;
    }
    function scroll() {
        frame = 0;
        if (!drag) return;
        const pane = drag.pane;
        const { top, bottom } = pane.getBoundingClientRect();
        const speed = Math.max(-14, Math.min(14, Math.min(0, y - top - 32) + Math.max(0, y - bottom + 32)));
        const previous = pane.scrollTop;
        if (speed) pane.scrollTop += speed;
        place();
        if (pane.scrollTop !== previous) frame = requestAnimationFrame(scroll);
    }
    function down(e: PointerEvent, id: string, index: number) {
        if (drag || !e.isPrimary || e.button !== 0) return;
        const grip = e.currentTarget as HTMLButtonElement;
        const pane = list.closest('main');
        if (!pane) return;
        const rect = grip.parentElement!.getBoundingClientRect();
        grip.setPointerCapture(e.pointerId);
        y = e.clientY;
        delta = 0;
        target = index;
        drag = {
            id,
            start: index,
            pointer: e.pointerId,
            order: prefs.order,
            offset: y - rect.top,
            height: rect.height,
            pane,
        };
    }
    function move(e: PointerEvent) {
        if (e.pointerId !== drag?.pointer) return;
        y = e.clientY;
        place();
        if (!frame) frame = requestAnimationFrame(scroll);
    }
    function commit(id: string, index: number) {
        const destination = prefs.order[index];
        if (destination && destination !== id) {
            reorder(prefs, id, destination);
            status = serviceName(id, prefs.configs) + '已移到第 ' + (index + 1) + ' 位';
        }
    }
    function finish(e: PointerEvent) {
        if (!drag || drag.pointer !== e.pointerId) return;
        const { id, order } = drag;
        y = e.clientY;
        place();
        cancel();
        if (order === prefs.order) commit(id, target);
    }
    function key(e: KeyboardEvent, id: string, i: number) {
        if (drag || !['ArrowUp', 'ArrowDown'].includes(e.key)) return;
        e.preventDefault();
        commit(id, i + (e.key === 'ArrowUp' ? -1 : 1));
    }
</script>

<svelte:window
    onblur={cancel}
    onkeydown={(e) => {
        if (e.key === 'Escape') cancel();
    }}
/>
<div
    class={['order', { sorting: !!drag }]}
    bind:this={list}
>
    {#each prefs.order as id, i (id)}
        {const name = $derived(serviceName(id, prefs.configs))}
        {const fallback = $derived(prefs.configs[id]?.after)}
        <div
            class={['service', { moving: drag?.id === id }]}
            style:transform={drag ? 'translateY(' + shift(i) + 'px)' : undefined}
        >
            <button
                class="grip"
                aria-label={'拖动排序 ' + name}
                aria-keyshortcuts="ArrowUp ArrowDown"
                title="拖动排序，也可聚焦后按 ↑ ↓"
                disabled={prefs.order.length < 2}
                onpointerdown={(e) => down(e, id, i)}
                onpointermove={move}
                onpointerup={finish}
                onpointercancel={cancel}
                onlostpointercapture={cancel}
                onkeydown={(e) => key(e, id, i)}><GripVertical /></button
            >
            <button
                class="pick"
                onclick={() => edit(id)}
                title={name}
            >
                <img
                    src={logo(id)}
                    alt=""
                    draggable="false"
                />
                <span>{name}</span><ChevronRight />
            </button>
            <small title={fallback ? serviceName(fallback, prefs.configs) + '失败时启用' : undefined}
                >{scopeLabel(id)}</small
            >
            <input
                type="checkbox"
                aria-label={'启用' + name}
                checked={prefs.enabled.includes(id)}
                onchange={(e) => toggle(prefs, id, e.currentTarget.checked)}
            />
        </div>
    {:else}<p>尚未添加服务。</p>{/each}
</div>
<span
    class="sr"
    role="status">{status}</span
>

<style>
    .order {
        position: relative;
        isolation: isolate;
    }
    .order .service {
        height: 45px;
        min-height: 45px;
        padding: 0 3px 0 0;
    }
    .order .grip {
        min-width: 26px;
        height: 34px;
        cursor: grab;
        touch-action: none;
        color: var(--muted);
        padding: 0;
    }
    .grip :global(svg) {
        width: 18px;
        height: 18px;
    }
    .order .grip:hover,
    .order .moving .grip {
        color: var(--accent);
    }
    .sorting {
        user-select: none;
        cursor: grabbing;
        background: var(--selected);
    }
    .sorting .service {
        background: var(--bg);
    }
    .sorting .service.moving {
        position: relative;
        z-index: 1;
        border-color: transparent;
        border-radius: 8px;
        box-shadow:
            0 0 0 1px var(--accent),
            0 4px 12px #0002;
    }
    .moving .grip {
        cursor: grabbing;
    }
    .order small {
        white-space: nowrap;
    }
    .sr {
        position: absolute;
        width: 1px;
        height: 1px;
        overflow: hidden;
        clip-path: inset(50%);
    }
</style>
