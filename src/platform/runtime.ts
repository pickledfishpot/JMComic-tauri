import { invoke } from "@tauri-apps/api/core";

export interface RuntimeInfo {
  productName: string;
  version: string;
  platform: string;
  desktop: boolean;
}

export function getRuntimeInfo(): Promise<RuntimeInfo> {
  return invoke<RuntimeInfo>("runtime_info");
}
