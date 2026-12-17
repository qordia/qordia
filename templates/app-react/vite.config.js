import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

// The runtime serves the folder the built page is in.
export default defineConfig({ base: './', plugins: [react()] });
