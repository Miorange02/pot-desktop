import { invoke } from '@tauri-apps/api/core';
import { flushSync, mount } from 'svelte';
import './style.css';
import Capture from './Capture.svelte';

const root = document.getElementById('app')!;
mount(Capture, { target: root });
flushSync();
// Hidden WebView2 windows can defer animation frames until shown. Force the
// first layout now so the native window can show with drag handlers installed.
const shade = root.querySelector('.shade');
if (shade) {
    shade.getBoundingClientRect();
    void invoke('capture_ready', { ticket: Number(new URLSearchParams(location.search).get('ticket')) });
}
