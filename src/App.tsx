import { useCallback, useEffect, useRef, useState } from "react";
import "./App.css";
import {
  cancelDownload,
  getPocSnapshot,
  mockImageUrl,
  onDownloadProgress,
  refreshCatalog,
  startDownload,
  type DownloadProgress,
  type PocSnapshot,
} from "./platform/poc";
import { getRuntimeInfo, type RuntimeInfo } from "./platform/runtime";

const terminalStatuses = new Set(["completed", "cancelled", "failed"]);

const statusLabels = {
  queued: "等待中",
  running: "下载中",
  completed: "已完成",
  cancelled: "已取消",
  failed: "失败",
};

function errorMessage(reason: unknown): string {
  if (typeof reason === "object" && reason !== null && "message" in reason) {
    const message = Reflect.get(reason, "message");
    if (typeof message === "string") return message;
  }
  return reason instanceof Error ? reason.message : String(reason);
}

function App() {
  const [info, setInfo] = useState<RuntimeInfo>();
  const [snapshot, setSnapshot] = useState<PocSnapshot>();
  const [progress, setProgress] = useState<DownloadProgress>();
  const [activeTask, setActiveTask] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [delayMs, setDelayMs] = useState(250);
  const [failDownload, setFailDownload] = useState(false);
  const [error, setError] = useState<string>();
  const terminalTasks = useRef(new Set<string>());

  const showError = useCallback((reason: unknown) => {
    setError(errorMessage(reason));
  }, []);

  const loadSnapshot = useCallback(async () => {
    try {
      setSnapshot(await getPocSnapshot());
    } catch (reason) {
      showError(reason);
    }
  }, [showError]);

  useEffect(() => {
    let active = true;
    getRuntimeInfo()
      .then((value) => {
        if (active) setInfo(value);
      })
      .catch((reason: unknown) => {
        if (active) showError(reason);
      });
    return () => {
      active = false;
    };
  }, [showError]);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;

    getPocSnapshot()
      .then((value) => {
        if (active) setSnapshot(value);
      })
      .catch((reason: unknown) => {
        if (active) showError(reason);
      });

    onDownloadProgress((event) => {
      if (!active) return;
      setProgress(event);
      if (terminalStatuses.has(event.status)) {
        terminalTasks.current.add(event.taskId);
        setActiveTask((current) =>
          current === event.taskId ? undefined : current,
        );
        void loadSnapshot();
      }
    }).then((stop) => {
      if (active) unlisten = stop;
      else stop();
    });

    return () => {
      active = false;
      unlisten?.();
    };
  }, [loadSnapshot, showError]);

  async function handleRefreshCatalog() {
    setBusy(true);
    setError(undefined);
    try {
      await refreshCatalog();
      await loadSnapshot();
    } catch (reason) {
      showError(reason);
    } finally {
      setBusy(false);
    }
  }

  async function handleStartDownload() {
    setError(undefined);
    try {
      const taskId = await startDownload("mock-item", {
        delayMs,
        failDownload,
      });
      setProgress(undefined);
      if (!terminalTasks.current.has(taskId)) setActiveTask(taskId);
    } catch (reason) {
      showError(reason);
    }
  }

  async function handleCancelDownload() {
    if (!activeTask) return;
    try {
      await cancelDownload(activeTask);
    } catch (reason) {
      showError(reason);
    }
  }

  const item = snapshot?.catalog[0];
  const percent = progress?.totalBytes
    ? Math.round((progress.downloadedBytes / progress.totalBytes) * 100)
    : 0;

  return (
    <main className="app-shell">
      <div className="workspace">
        <section className="status-card" aria-labelledby="app-title">
          <p className="eyebrow">Framework baseline</p>
          <h1 id="app-title">JMComic Tauri</h1>
          <p className="platforms">Windows · macOS · Android · iOS</p>

          {info ? (
            <dl className="runtime-details">
              <div>
                <dt>应用</dt>
                <dd>{info.productName}</dd>
              </div>
              <div>
                <dt>版本</dt>
                <dd>{info.version}</dd>
              </div>
              <div>
                <dt>平台</dt>
                <dd>{info.platform}</dd>
              </div>
              <div>
                <dt>桌面模式</dt>
                <dd>{info.desktop ? "是" : "否"}</dd>
              </div>
            </dl>
          ) : (
            <p className="loading">正在连接 Rust 核心…</p>
          )}
        </section>

        <section className="status-card" aria-labelledby="poc-title">
          <p className="eyebrow">Desktop PoC · mock only</p>
          <h2 id="poc-title">核心链路验证</h2>
          <p className="platforms">SQLite · 图片协议 · 下载事件</p>

          {item ? (
            <div className="catalog-item">
              <img src={mockImageUrl(item.coverId)} alt="Mock cover" />
              <div>
                <h3>{item.title}</h3>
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
                disabled={Boolean(activeTask)}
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
                onChange={(event) =>
                  setFailDownload(event.currentTarget.checked)
                }
                disabled={Boolean(activeTask)}
              />
              注入下载失败
            </label>
          </div>

          <div className="actions">
            <button
              type="button"
              onClick={handleRefreshCatalog}
              disabled={busy}
            >
              {busy ? "刷新中…" : "加载 mock 目录"}
            </button>
            <button
              type="button"
              onClick={handleStartDownload}
              disabled={!item || Boolean(activeTask)}
            >
              开始下载
            </button>
            <button
              type="button"
              onClick={handleCancelDownload}
              disabled={!activeTask}
            >
              取消下载
            </button>
          </div>

          <div className="download-status" aria-live="polite">
            <div>
              <span>
                {progress ? statusLabels[progress.status] : "尚未开始"}
              </span>
              <span>{progress ? `${percent}%` : ""}</span>
            </div>
            <progress max={100} value={percent} aria-label="下载进度" />
            <p>持久化任务数：{snapshot?.downloads.length ?? 0}</p>
          </div>
        </section>
      </div>

      {error ? (
        <p role="alert" className="error-message">
          {error}
        </p>
      ) : null}
    </main>
  );
}

export default App;
