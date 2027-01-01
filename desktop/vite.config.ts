import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

export default defineConfig({
    plugins: [svelte()],
    clearScreen: false,
    build: { rollupOptions: { input: ['index.html', 'capture.html'] } },
});
