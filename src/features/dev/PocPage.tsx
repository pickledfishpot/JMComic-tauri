import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { errorMessage } from "../../platform/errors";
import {
  cancelDownload,
  getPocSnapshot,
  mockImageUrl,
  refreshCatalog,
  startDownload,
  type MockOptions,
} from "../../platform/poc";
import { pocKeys } from "../../platform/queries";
import { PageHeader } from "../../shared/ui/PageHeader";
import { useDownloadEvents } from "../downloads/downloadEventsContext";
import { statusLabels, terminalStatuses } from "../downloads/status";

export function PocPage() {
  const queryClient = useQueryClient();
  const { progress, terminalTasks, resetProgress } = useDownloadEvents();
  const [activeTask, setActiveTask] = useState<string>();
  const [delayMs, setDelayMs] = useState(250);
  const [failDownload, setFailDownload] = useState(false);

  const snapshotQuery = useQuery({
    queryKey: pocKeys.snapshot,
    queryFn: getPocSnapshot,
  });

  const refreshMutation = useMutation({
    mutationFn: refreshCatalog,
    onSuccess: () =>
      queryClient.invalidateQueries({ queryKey: pocKeys.snapshot }),
  });

  const startMutation = useMutation({
    mutationFn: (options: MockOptions) => startDownload("mock-item", options),
    onSuccess: (taskId) => {
      resetProgress();
      if (!terminalTasks.current.has(taskId)) setActiveTask(taskId);
    },
  });

  const cancelMutation = useMutation({
    mutationFn: cancelDownload,
  });

  const activeTaskId =
    activeTask &&
    !(progress?.taskId === activeTask && terminalStatuses.has(progress.status))
      ? activeTask
      : undefined;
  const item = snapshotQuery.data?.catalog[0];
  const percent = progress?.totalBytes
    ? Math.round((progress.downloadedBytes / progress.totalBytes) * 100)
    : 0;
  const error =
    snapshotQuery.error ??
    refreshMutation.error ??
    startMutation.error ??
    cancelMutation.error;

  return (
    <div className="page-stack">
      <PageHeader
        eyebrow="Desktop PoC · mock only"
        title="核心链路验证"
        description="SQLite · 图片协议 · 下载事件；不访问真实上游。"
      />

      {error ? <p role="alert">{errorMessage(error)}</p> : null}

      <section className="status-card">
        {item ? (
          <div className="catalog-item">
            <img src={mockImageUrl(item.coverId)} alt="Mock cover" />
            <div>
              <h2>{item.title}</h2>
              <p>{item.id}</p>
            </div>
          </div>
        ) : (
          <p className="loading">目录尚未加载。</p>
        )}

        <div className="mock-controls">
          <label>
            分片延迟
            <select
              value={delayMs}
              onChange={(event) =>
                setDelayMs(Number(event.currentTarget.value))
              }
              disabled={Boolean(activeTaskId)}
            >
              <option value={0}>无延迟</option>
              <option value={250}>250 ms</option>
              <option value={1000}>1 秒</option>
            </select>
          </label>
          <label className="checkbox-label">
            <input
              type="checkbox"
              checked={failDownload}
              onChange={(event) => setFailDownload(event.currentTarget.checked)}
              disabled={Boolean(activeTaskId)}
            />
            注入下载失败
          </label>
        </div>

        <div className="actions">
          <button
            type="button"
            onClick={() => refreshMutation.mutate()}
            disabled={refreshMutation.isPending}
          >
            {refreshMutation.isPending ? "刷新中…" : "加载 mock 目录"}
          </button>
          <button
            type="button"
            onClick={() => startMutation.mutate({ delayMs, failDownload })}
            disabled={!item || Boolean(activeTaskId) || startMutation.isPending}
          >
            开始下载
          </button>
          <button
            type="button"
            onClick={() => activeTaskId && cancelMutation.mutate(activeTaskId)}
            disabled={!activeTaskId || cancelMutation.isPending}
          >
            取消下载
          </button>
        </div>

        <div className="download-status" aria-live="polite">
          <div>
            <span>{progress ? statusLabels[progress.status] : "尚未开始"}</span>
            <span>{progress ? `${percent}%` : ""}</span>
          </div>
          <progress max={100} value={percent} aria-label="下载进度" />
          <p>持久化任务数：{snapshotQuery.data?.downloads.length ?? 0}</p>
        </div>
      </section>
    </div>
  );
}
