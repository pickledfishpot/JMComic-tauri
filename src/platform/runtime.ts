import { invoke } from "@tauri-apps/api/core";
import type { RuntimeInfo } from "./generated/RuntimeInfo";

export type { RuntimeInfo } from "./generated/RuntimeInfo";

export const runtimeKeys = {
  info: ["runtime", "info"] as const,
};

export function getRuntimeInfo(): Promise<RuntimeInfo> {
  return invoke<RuntimeInfo>("runtime_info");
}
