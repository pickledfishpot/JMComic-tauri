import { useQuery } from "@tanstack/react-query";
import { errorMessage } from "../../platform/errors";
import { getPocSnapshot } from "../../platform/poc";
import { pocKeys } from "../../platform/queries";
import { PageHeader } from "../../shared/ui/PageHeader";
import { statusLabels } from "./status";

export function DownloadsPage() {
  const {
    data: snapshot,
    error,
    isLoading,
  } = useQuery({
    queryKey: pocKeys.snapshot,
    queryFn: getPocSnapshot,
  });

  return (
    <div className="page-stack">
      <PageHeader
        eyebrow="Downloads"
        title="下载"
        description="查看 PoC 持久化任务；正式下载管理将在后续接入。"
      />

      {isLoading ? <p className="loading">正在读取下载任务…</p> : null}
      {error ? <p role="alert">{errorMessage(error)}</p> : null}
      {snapshot?.downloads.length ? (
        <div className="task-list">
          {snapshot.downloads.map((task) => (
            <article key={task.taskId} className="task-row">
              <div>
                <h2>{task.assetId}</h2>
                <p>{task.taskId}</p>
              </div>
              <span className={`status-badge status-${task.status}`}>
                {statusLabels[task.status]}
              </span>
            </article>
          ))}
        </div>
      ) : null}
      {snapshot && !snapshot.downloads.length ? (
        <section className="empty-state">
          <h2>暂无下载任务</h2>
          <p>可在“开发 PoC”页面创建 mock 下载。</p>
        </section>
      ) : null}
    </div>
  );
}
