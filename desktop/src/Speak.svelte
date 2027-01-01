<script lang="ts">
    import { Volume2, Square } from '@lucide/svelte';
    import {playing,play} from './speech';
    import type {Preferences} from './preferences';
    import type {Target} from './reader';
    let {id,title,text,lang='auto',accent,prefs,label=''}:{id:string;title:string;text:string;lang?:Target|'auto';accent?:string;prefs:Preferences;label?:string}=$props();
</script>
<button title={$playing===id?'停止朗读':title} aria-label={$playing===id?'停止朗读':title} disabled={!text.trim()} aria-pressed={$playing===id} onclick={()=>play(id,text,lang,prefs,accent)}>
    {#if $playing===id}<Square fill="currentColor"/>{:else}<Volume2/>{/if}{label}
</button>
