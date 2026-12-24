import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

const servidor = 'http://localhost:3000'

export default defineConfig({
  base: '/',
  plugins: [svelte()],
  server: { proxy: { '/api': servidor, '/datos': servidor } },
  // MapLibre pesa cerca de 1 MB y va en su propio trozo, que se pide después de pintar la interfaz.
  build: { chunkSizeWarningLimit: 1200, rolldownOptions: { input: ['index.html', 'metodo.html'] } },
  worker: { format: 'es' },
})
