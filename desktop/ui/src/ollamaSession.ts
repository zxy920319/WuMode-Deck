import { shallowRef } from "vue";
import { windowSession } from "./scanSession";

// The monitor can read names only. It never grants an unload capability.
export type ModelNames = { names: string[]; at_ms: number };
export const useOllamaNames = windowSession(() => shallowRef<ModelNames>());
