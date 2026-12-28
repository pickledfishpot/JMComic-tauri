import type { DownloadStatus } from "../../platform/generated/DownloadStatus";

export const terminalStatuses = new Set<DownloadStatus>([
  "completed",
  "cancelled",
  "failed",
]);

export const statusLabels: Record<DownloadStatus, string> = {
  queued: "等待中",
  running: "下载中",
  completed: "已完成",
  cancelled: "已取消",
  failed: "失败",
};
