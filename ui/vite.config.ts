import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
export default defineConfig({
  plugins: [react()],
  server: { proxy: { "/api": "http://localhost:7878", "/webhook": "http://localhost:7878", "/webhook-test": "http://localhost:7878" } },
  build: { chunkSizeWarningLimit: 900 },
});
