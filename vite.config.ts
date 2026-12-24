import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    host: '127.0.0.1',
    port: 1420,
    strictPort: true,
    // Rust build artifacts are not frontend source and may be locked on Windows.
    watch: { ignored: ['**/src-tauri', '**/src-tauri/**', '**/target', '**/target/**'] },
  },
  build: { target: 'es2022', sourcemap: false },
});
