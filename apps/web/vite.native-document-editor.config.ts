import { resolve } from "node:path";
import { defineConfig, mergeConfig, type ConfigEnv } from "vite";
import facetsConfig, { repositoryRoot, webRoot } from "./vite.config";

export default defineConfig((env: ConfigEnv) =>
  mergeConfig(typeof facetsConfig === "function" ? facetsConfig(env) : facetsConfig, {
    root: resolve(webRoot, "src/native-document-editor"),
    base: "./",
    build: {
      outDir: resolve(repositoryRoot, process.env.FACETS_NATIVE_EDITOR_OUT ?? "apps/iphone/Bridge/editor"),
      emptyOutDir: true,
      modulePreload: false,
      rollupOptions: {
        input: resolve(webRoot, "src/native-document-editor/index.html")
      }
    }
  })
);
