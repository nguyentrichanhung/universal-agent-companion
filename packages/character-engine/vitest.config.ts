import { defineConfig } from 'vitest/config';
export default defineConfig({ test: { include: ['packages/character-engine/test/**/*.test.ts', 'apps/desktop/test/**/*.test.ts'] } });
