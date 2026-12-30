import { mount } from 'svelte';
import { getCurrentWindow } from '@tauri-apps/api/window';
import './style.css';

async function start() {
    const page =
        getCurrentWindow().label === 'capture'
            ? await import('./Capture.svelte')
            : getCurrentWindow().label === 'settings'
              ? await import('./Settings.svelte')
              : await import('./App.svelte');
    mount(page.default, { target: document.getElementById('app')! });
}
void start();
