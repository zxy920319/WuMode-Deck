// Keep fixtures outside the application bundle. The review file works offline via file://.
import { build } from "vite";
import vue from "@vitejs/plugin-vue";
import { mkdir, readFile, writeFile } from "node:fs/promises";
const result = await build({
  configFile: false,
  // BatchCleanup accepts fixture data. Keep its native fallback out of the
  // offline gallery, and fail loudly if a preview ever tries to invoke it.
  plugins: [vue(), {
    name: "fixture-only-batch",
    enforce: "pre",
    resolveId(id, importer) {
      if (id === "@tauri-apps/api/core" && importer?.split("?")[0].endsWith("/BatchCleanup.vue"))
        return "\0preview-no-ipc";
    },
    load(id) {
      if (id === "\0preview-no-ipc")
        return 'export function invoke(){throw Error("Native calls are disabled in previews")} export const Channel = invoke;';
    },
  }],
  build: {
    write: false,
    cssCodeSplit: false,
    assetsInlineLimit: 100000,
    rollupOptions: {
      input: "src/patterns/main.ts",
      output: { format: "iife", inlineDynamicImports: true },
    },
  },
});
const output = (Array.isArray(result) ? result[0] : result).output;
const js = output.find((o) => o.type === "chunk");
const css = output.find((o) => o.fileName.endsWith(".css"));
if (
  output.length !== 2 ||
  !css ||
  !js ||
  Object.keys(js.modules).some((m) => m.includes("@tauri-apps"))
) {
  throw Error(
    "Review file must contain only the UI script and styles, without IPC.",
  );
}
const page = (await readFile("patterns.html", "utf8"))
  .replace("connect-src 'self' ws://127.0.0.1:1421", "connect-src 'none'")
  .replace("script-src 'self'", "script-src")
  .replace("</head>", () => "<style>" + css.source + "</style></head>")
  .replace(
    /<script type="module".*?<\/script>/,
    () =>
      "<script>" + js.code.replace(/<\/script/gi, "<\\/script") + "</script>",
  );
await mkdir("patterns-dist", { recursive: true });
await writeFile("patterns-dist/Deck.html", page);
console.log("patterns-dist/Deck.html");
