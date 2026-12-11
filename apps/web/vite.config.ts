import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { resolve } from "node:path";
import { defineConfig } from "vite";
import tanstackVendorAliases from "../../scripts/tanstack-vendor-aliases.json";

export const webRoot = import.meta.dirname;
export const repositoryRoot = resolve(webRoot, "../..");

const vendoredTanStackAlias = Object.fromEntries(
  Object.entries(tanstackVendorAliases.viteAliases).map(([specifier, path]) => [
    specifier,
    resolve(repositoryRoot, path)
  ])
);

export default defineConfig(({ command, mode }) => {
  assertNoPackagedSyncLinkOverride(command);

  return {
    root: webRoot,
    envDir: repositoryRoot,
    define: {
      __FACETS_PERF_OBSERVERS__: JSON.stringify(mode === "perf-observers")
    },
    plugins: [
      react(),
      tailwindcss()
    ],
    server: {
      fs: { allow: [repositoryRoot] }
    },
    build: {
      outDir: "dist",
      rollupOptions: {
        // The Android screens build only for the Android app (`--mode android`), so the Mac app's bundle
        // carries none of them.
        input: {
          main: resolve(webRoot, "index.html"),
          ...(mode === "android" ? { android: resolve(webRoot, "android.html") } : {})
        }
      }
    },
    resolve: {
      alias: {
        "@facets/contracts": resolve(repositoryRoot, "packages/contracts/src"),
        "@facets/ui": resolve(repositoryRoot, "packages/ui"),
        ...vendoredTanStackAlias
      }
    }
  };
});

function assertNoPackagedSyncLinkOverride(command: string): void {
  if (command !== "build") {
    return;
  }

  const syncLinkBaseUrl = process.env.VITE_FACETS_SYNC_LINK_BASE_URL?.trim();
  if (syncLinkBaseUrl) {
    throw new Error(
      "production web builds must use the host-owned default account link URL; unset VITE_FACETS_SYNC_LINK_BASE_URL before packaging",
    );
  }
}
