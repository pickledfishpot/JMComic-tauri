import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import {
  cancelChapterDownload,
  chapterDownloadKeys,
  deleteChapterDownload,
  downloadChapter,
  getChapterDownloads,
  pauseChapterDownload,
  resumeChapterDownload,
} from "../../platform/downloads";
import { errorMessage } from "../../platform/errors";
import { PageHeader } from "../../shared/ui/PageHeader";
import { deletableStatuses, statusLabels } from "./status";

type DownloadInput = {
  chapterId: string;
  catalogId?: string;
};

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
    mutationFn: (input: DownloadInput) =>
      downloadChapter(input.chapterId, input.catalogId),
    onSuccess: invalidateTasks,
  });
  const cancelMutation = useMutation({
    mutationFn: (taskId: string) => cancelChapterDownload(taskId),
    onSuccess: invalidateTasks,
  });
  const pauseMutation = useMutation({
    mutationFn: (taskId: string) => pauseChapterDownload(taskId),
    onSuccess: invalidateTasks,
  });
  const resumeMutation = useMutation({
    mutationFn: (input: DownloadInput) =>
      resumeChapterDownload(input.chapterId, input.catalogId),
    onSuccess: invalidateTasks,
  });
  const [deleteConfirmation, setDeleteConfirmation] = useState<string>();
  const deleteMutation = useMutation({
    mutationFn: (taskId: string) => deleteChapterDownload(taskId),
    onSuccess: () => {
      setDeleteConfirmation(undefined);
      void invalidateTasks();
    },
  });
  const actionError =
    downloadMutation.error ??
    cancelMutation.error ??
    pauseMutation.error ??
    resumeMutation.error ??
    deleteMutation.error;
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
        description="多章节按顺序排队，支持暂停恢复、取消、断点重试，以及非活动任务和本地文件删除。"
      />

      {isLoading ? <p className="loading">正在读取下载任务…</p> : null}
      {error ? <p role="alert">{errorMessage(error)}</p> : null}
      {actionError ? <p role="alert">{errorMessage(actionError)}</p> : null}
      {deleteMutation.isSuccess ? (
        <p role="status">下载任务及本地文件已删除。</p>
      ) : null}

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
                  <>
                    <button
                      type="button"
                      onClick={() => pauseMutation.mutate(task.taskId)}
                      disabled={pauseMutation.isPending}
                    >
                      {pauseMutation.isPending ? "暂停中…" : "暂停"}
                    </button>
                    <button
                      type="button"
                      onClick={() => cancelMutation.mutate(task.taskId)}
                      disabled={cancelMutation.isPending}
                    >
                      {cancelMutation.isPending ? "取消中…" : "取消"}
                    </button>
                  </>
                ) : null}
                {task.status === "paused" ? (
                  <button
                    type="button"
                    onClick={() =>
                      resumeMutation.mutate({
                        chapterId: task.chapterId,
                        catalogId: task.catalogId,
                      })
                    }
                    disabled={resumeMutation.isPending}
                  >
                    {resumeMutation.isPending ? "恢复中…" : "恢复"}
                  </button>
                ) : null}
                {task.status === "failed" || task.status === "cancelled" ? (
                  <button
                    type="button"
                    onClick={() =>
                      downloadMutation.mutate({
                        chapterId: task.chapterId,
                        catalogId: task.catalogId,
                      })
                    }
                    disabled={downloadMutation.isPending}
                  >
                    {downloadMutation.isPending ? "重试中…" : "重试"}
                  </button>
                ) : null}
                {deletableStatuses.has(task.status) ? (
                  deleteConfirmation === task.taskId ? (
                    <div
                      className="delete-confirmation"
                      aria-label={`确认删除 ${task.title}`}
                    >
                      <p>将同时删除本地文件，此操作不可恢复。</p>
                      <button
                        type="button"
                        onClick={() => deleteMutation.mutate(task.taskId)}
                        disabled={deleteMutation.isPending}
                      >
                        {deleteMutation.isPending ? "删除中…" : "确认删除"}
                      </button>
                      <button
                        type="button"
                        onClick={() => setDeleteConfirmation(undefined)}
                        disabled={deleteMutation.isPending}
                      >
                        保留
                      </button>
                    </div>
                  ) : (
                    <button
                      type="button"
                      onClick={() => setDeleteConfirmation(task.taskId)}
                      disabled={deleteMutation.isPending}
                    >
                      删除
                    </button>
                  )
                ) : null}
              </div>
            </article>
          ))}
        </div>
      ) : null}

      {tasks && !tasks.length ? (
        <section className="empty-state">
          <h2>暂无下载任务</h2>
          <p>可在搜索页的漫画详情中下载章节。</p>
        </section>
      ) : null}
    </div>
  );
}
