import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { errorMessage } from "../../platform/errors";
import {
  clearReaderCache,
  getReaderCacheUsage,
  readerKeys,
} from "../../platform/reader";
import { getRuntimeInfo, runtimeKeys } from "../../platform/runtime";
import { PageHeader } from "../../shared/ui/PageHeader";

export function SettingsPage() {
  const queryClient = useQueryClient();
  const {
    data: info,
    error,
    isLoading,
  } = useQuery({
    queryKey: runtimeKeys.info,
    queryFn: getRuntimeInfo,
    staleTime: Infinity,
  });
  const {
    data: cacheUsage,
    error: cacheError,
    isLoading: cacheLoading,
  } = useQuery({
    queryKey: readerKeys.cacheUsage,
    queryFn: getReaderCacheUsage,
  });
  const clearMutation = useMutation({
    mutationFn: clearReaderCache,
    onSuccess: (usage) =>
      queryClient.setQueryData(readerKeys.cacheUsage, usage),
  });

  return (
    <div className="page-stack">
      <PageHeader
        eyebrow="Settings"
        title="设置"
        description="应用运行时、框架信息与阅读缓存。"
      />

      {isLoading ? <p className="loading">正在连接 Rust 核心…</p> : null}
      {error ? <p role="alert">{errorMessage(error)}</p> : null}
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
      ) : null}

      <section aria-labelledby="reader-cache-settings">
        <h2 id="reader-cache-settings">阅读缓存</h2>
        <p>仅包含在线阅读图片，不包括已下载章节和离线数据。</p>
        {cacheLoading ? <p className="loading">正在读取缓存占用…</p> : null}
        {cacheError ? <p role="alert">{errorMessage(cacheError)}</p> : null}
        {cacheUsage ? (
          <p>
            共 {cacheUsage.imageCount} 张，{formatBytes(cacheUsage.totalBytes)}{" "}
            / {formatBytes(cacheUsage.maxBytes)}
          </p>
        ) : null}
        <button
          type="button"
          onClick={() => clearMutation.mutate()}
          disabled={clearMutation.isPending || !cacheUsage}
        >
          {clearMutation.isPending ? "清理中…" : "清理阅读缓存"}
        </button>
        {clearMutation.error ? (
          <p role="alert">{errorMessage(clearMutation.error)}</p>
        ) : null}
        {clearMutation.isSuccess ? (
          <p role="status">阅读缓存已清理，下载与离线数据未受影响。</p>
        ) : null}
      </section>
    </div>
  );
}

function formatBytes(bytes: number): string {
  const kib = 1024;
  const mib = kib * 1024;
  if (bytes >= mib) return `${(bytes / mib).toFixed(1)} MiB`;
  if (bytes >= kib) return `${(bytes / kib).toFixed(1)} KiB`;
  return `${bytes} B`;
}
