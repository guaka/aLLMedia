import { svelte } from "@sveltejs/vite-plugin-svelte";
export default {
  plugins: [svelte()],
  build: {
    rollupOptions: {
      output: { entryFileNames: "app.js", assetFileNames: "app.[ext]" },
    },
  },
};
