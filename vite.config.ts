import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'

const host = process.env.TAURI_DEV_HOST

// https://vite.dev/config/
export default defineConfig({
  plugins: [svelte()],

  // Vite options tailored for Tauri development
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: 'ws',
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },
  envPrefix: ['VITE_', 'TAURI_ENV_*'],

  // La salida va a `dist/web` y no a `dist`: Vite vacía su carpeta de
  // salida antes de cada build, y `dist/` también guarda los paquetes de
  // release (`dist/arch`, `dist/debian`, …). Con `outDir: 'dist'`, un
  // `make install` (que compila en el checkout del host) los borraba todos.
  build: {
    outDir: 'dist/web',
  },
})
