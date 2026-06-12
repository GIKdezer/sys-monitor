import { defineConfig } from 'vite';

export default defineConfig({
  // Явно указываем базовый путь для статики
  base: '/',
  server: {
    port: 5173,
    strictPort: true,
    watch: {
      ignored: ['**/src-tauri/**']
    }
  }
});