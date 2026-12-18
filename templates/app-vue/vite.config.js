import vue from '@vitejs/plugin-vue';
import { defineConfig } from 'vite';

// The runtime serves the folder the built page is in.
export default defineConfig({ base: './', plugins: [vue()] });
