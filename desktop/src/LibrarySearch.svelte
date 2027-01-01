<script lang="ts">
    import { Search, X } from '@lucide/svelte';
    let {
        value = $bindable(),
        placeholder,
        count,
        total,
    }: { value: string; placeholder: string; count: number; total: number } = $props();
    let field: HTMLInputElement;
</script>

<div class="search-field">
    <Search size={16} />
    <input
        type="search"
        aria-label={placeholder}
        {placeholder}
        bind:value
        bind:this={field}
    />
    {#if value}
        <button
            title="清除搜索"
            onclick={() => {
                value = '';
                field.focus();
            }}><X /></button
        >
    {/if}
    <small aria-live="polite">{value ? count + ' / ' + total : total + ' 条'}</small>
</div>

<style>
    .search-field {
        display: flex;
        align-items: center;
        gap: 6px;
        background: var(--body);
        border-radius: 9px;
        min-width: 0;
        flex: 1;
        padding: 0 10px;
        height: 34px;
        color: var(--muted);
    }
    .search-field:focus-within {
        box-shadow: inset 0 0 0 1.5px var(--accent);
    }
    .search-field input[type='search'] {
        min-width: 0;
        width: 0;
        flex: 1;
        margin: 0;
        background: transparent;
        border: none;
        padding: 0;
        color: var(--text);
        font-size: 14px;
        outline: none;
    }
    input::-webkit-search-cancel-button {
        display: none;
    }
    button {
        height: 23px;
        min-width: 22px;
        padding: 2px;
    }
    small {
        font-variant-numeric: tabular-nums;
        white-space: nowrap;
    }
</style>
