import { sveltekit } from '@sveltejs/kit/vite';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vite';

export default defineConfig({
	plugins: [tailwindcss(), sveltekit()],
	server: {
		host: '0.0.0.0',
		port: 5173,
		proxy: {
			'/api': {
				target: 'http://127.0.0.1:8080',
				ws: true,
				changeOrigin: true
			},
			'/static': {
				target: 'http://127.0.0.1:8080',
				changeOrigin: true
			}
		}
	}
});
