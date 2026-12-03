import { resolve } from 'node:path';
import { defineConfig } from 'vite';

export default defineConfig({
  build: {
    rolldownOptions: {
      input: {
        overlay: resolve(import.meta.dirname, 'overlay.html'),
        preview: resolve(import.meta.dirname, 'preview.html'),
      },
    },
  },
});
