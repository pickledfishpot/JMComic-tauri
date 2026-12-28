import { invoke } from "@tauri-apps/api/core";
import type { LoginInput } from "./generated/LoginInput";
import type { SessionView } from "./generated/SessionView";

export const sessionKeys = {
  current: ["session", "current"] as const,
};

export function getSession(): Promise<SessionView> {
  return invoke<SessionView>("session_snapshot");
}

export function login(input: LoginInput): Promise<SessionView> {
  return invoke<SessionView>("login", { input });
}

export function logout(): Promise<SessionView> {
  return invoke<SessionView>("logout");
}

export type { LoginInput, SessionView };
