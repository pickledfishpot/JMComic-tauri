import { useQueryClient } from "@tanstack/react-query";
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import {
  chapterDownloadKeys,
  onChapterDownloadProgress,
} from "../../platform/downloads";
import { onDownloadProgress, type DownloadProgress } from "../../platform/poc";
import { pocKeys } from "../../platform/queries";
import { DownloadEventsContext } from "./downloadEventsContext";
import { terminalStatuses } from "./status";

export function DownloadEventsProvider({ children }: { children: ReactNode }) {
  const queryClient = useQueryClient();
  const [progress, setProgress] = useState<DownloadProgress>();
  const terminalTasks = useRef(new Set<string>());
  const resetProgress = useCallback(() => setProgress(undefined), []);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;

    onDownloadProgress((event) => {
      if (!active) return;
      setProgress(event);
      if (terminalStatuses.has(event.status)) {
        terminalTasks.current.add(event.taskId);
        void queryClient.invalidateQueries({ queryKey: pocKeys.snapshot });
      }
    }).then((stop) => {
      if (active) unlisten = stop;
      else stop();
    });

    return () => {
      active = false;
      unlisten?.();
    };
  }, [queryClient]);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;

    onChapterDownloadProgress(() => {
      if (!active) return;
      void queryClient.invalidateQueries({
        queryKey: chapterDownloadKeys.snapshot,
      });
    }).then((stop) => {
      if (active) unlisten = stop;
      else stop();
    });

    return () => {
      active = false;
      unlisten?.();
    };
  }, [queryClient]);

  return (
    <DownloadEventsContext.Provider
      value={{ progress, terminalTasks, resetProgress }}
    >
      {children}
    </DownloadEventsContext.Provider>
  );
}
