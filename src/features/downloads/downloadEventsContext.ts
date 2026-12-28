import { createContext, useContext, type RefObject } from "react";
import type { DownloadProgress } from "../../platform/poc";

export interface DownloadEventsValue {
  progress?: DownloadProgress;
  terminalTasks: RefObject<Set<string>>;
  resetProgress: () => void;
}

export const DownloadEventsContext = createContext<DownloadEventsValue | null>(
  null,
);

export function useDownloadEvents(): DownloadEventsValue {
  const value = useContext(DownloadEventsContext);
  if (!value) {
    throw new Error(
      "useDownloadEvents must be used within DownloadEventsProvider",
    );
  }
  return value;
}
