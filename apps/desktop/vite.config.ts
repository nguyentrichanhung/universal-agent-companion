import { resolve } from 'node:path';
import { defineConfig } from 'vite';

export default defineConfig({
  build: {
    rolldownOptions: {
      input: {
        overlay: resolve(import.meta.dirname, 'overlay.html'),
        preview: resolve(import.meta.dirname, 'preview.html'),
        notice: resolve(import.meta.dirname, 'notice.html'),
        notebook: resolve(import.meta.dirname, 'notebook.html'),
        bubble: resolve(import.meta.dirname, 'bubble.html'),
      },
    },
  },
});
