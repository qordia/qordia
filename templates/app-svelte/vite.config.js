import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vite';

// The runtime serves the folder the built page is in.
export default defineConfig({ base: './', plugins: [svelte()] });
