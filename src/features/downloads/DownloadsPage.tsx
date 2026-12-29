import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  cancelChapterDownload,
  chapterDownloadKeys,
  downloadChapter,
  getChapterDownloads,
} from "../../platform/downloads";
import { errorMessage } from "../../platform/errors";
import { PageHeader } from "../../shared/ui/PageHeader";
import { statusLabels } from "./status";

export function DownloadsPage() {
  const queryClient = useQueryClient();
  const {
    data: tasks,
    error,
    isLoading,
  } = useQuery({
    queryKey: chapterDownloadKeys.snapshot,
    queryFn: getChapterDownloads,
  });
  const invalidateTasks = () =>
    queryClient.invalidateQueries({ queryKey: chapterDownloadKeys.snapshot });
  const downloadMutation = useMutation({
    mutationFn: (chapterId: string) => downloadChapter(chapterId),
    onSuccess: invalidateTasks,
  });
  const cancelMutation = useMutation({
    mutationFn: (taskId: string) => cancelChapterDownload(taskId),
    onSuccess: invalidateTasks,
  });
  const actionError = downloadMutation.error ?? cancelMutation.error;
  const queuePositions = new Map(
    (tasks ?? [])
      .filter((task) => task.status === "queued")
      .map((task, index) => [task.taskId, index + 1] as const),
  );

  return (
    <div className="page-stack">
      <PageHeader
        eyebrow="Downloads"
        title="下载"
        description="多章节按提交顺序排队，单任务串行下载，支持取消以及失败或取消后的断点重试。"
      />

      {isLoading ? <p className="loading">正在读取下载任务…</p> : null}
      {error ? <p role="alert">{errorMessage(error)}</p> : null}
      {actionError ? <p role="alert">{errorMessage(actionError)}</p> : null}

      {tasks?.length ? (
        <div className="task-list">
          {tasks.map((task) => (
            <article key={task.taskId} className="task-row chapter-task-row">
              <div className="task-details">
                <h2>{task.title}</h2>
                <p>{task.chapterId}</p>
                <div className="task-progress">
                  <progress
                    value={task.completedPages}
                    max={task.totalPages}
                    aria-label={`${task.title} 下载进度`}
                  />
                  <span>
                    {task.completedPages} / {task.totalPages} 页
                  </span>
                </div>
              </div>
              <div className="task-actions">
                <span className={`status-badge status-${task.status}`}>
                  {statusLabels[task.status]}
                </span>
                {task.status === "queued" ? (
                  <span>排队第 {queuePositions.get(task.taskId)} 位</span>
                ) : null}
                {task.status === "queued" || task.status === "running" ? (
                  <button
                    type="button"
                    onClick={() => cancelMutation.mutate(task.taskId)}
                    disabled={cancelMutation.isPending}
                  >
                    {cancelMutation.isPending ? "取消中…" : "取消"}
                  </button>
                ) : null}
                {task.status === "failed" || task.status === "cancelled" ? (
                  <button
                    type="button"
                    onClick={() => downloadMutation.mutate(task.chapterId)}
                    disabled={downloadMutation.isPending}
                  >
                    {downloadMutation.isPending ? "重试中…" : "重试"}
                  </button>
                ) : null}
              </div>
            </article>
          ))}
        </div>
      ) : null}

      {tasks && !tasks.length ? (
        <section className="empty-state">
          <h2>暂无下载任务</h2>
          <p>可在目录搜索的漫画详情中下载章节。</p>
        </section>
      ) : null}
    </div>
  );
}
