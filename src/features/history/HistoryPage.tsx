import { useQuery } from "@tanstack/react-query";
import { Link } from "react-router-dom";
import { errorMessage } from "../../platform/errors";
import { getRecentReading, readingKeys } from "../../platform/progress";
import { PageHeader } from "../../shared/ui/PageHeader";

export function HistoryPage() {
  const {
    data: items,
    error,
    isLoading,
  } = useQuery({
    queryKey: readingKeys.recent,
    queryFn: getRecentReading,
  });

  return (
    <div className="page-stack">
      <PageHeader
        eyebrow="Reading history"
        title="最近阅读"
        description="按最近阅读时间排列，继续阅读时恢复到上次页码。"
      />

      {isLoading ? <p className="loading">正在读取最近阅读…</p> : null}
      {error ? <p role="alert">{errorMessage(error)}</p> : null}

      {items?.length ? (
        <div className="task-list">
          {items.map((item) => (
            <article key={item.chapterId} className="task-row history-row">
              <div className="task-details">
                <h2>{item.catalogTitle}</h2>
                <p>
                  {item.title} · {item.author}
                </p>
                <div className="task-progress">
                  <progress
                    value={item.pageIndex}
                    max={item.pageCount}
                    aria-label={`${item.title} 阅读进度`}
                  />
                  <span>
                    读到第 {item.pageIndex} / {item.pageCount} 页
                  </span>
                </div>
              </div>
              <Link
                className="continue-link"
                to={`${item.offlineAvailable ? "/offline" : "/reader"}/${encodeURIComponent(item.chapterId)}${item.offlineAvailable ? "" : `?catalogId=${encodeURIComponent(item.catalogId)}`}`}
              >
                {item.offlineAvailable ? "离线续读" : "继续阅读"}
              </Link>
            </article>
          ))}
        </div>
      ) : null}

      {items && !items.length ? (
        <section className="empty-state">
          <h2>暂无阅读记录</h2>
          <p>打开任意章节并滚动阅读后，会在这里显示进度。</p>
        </section>
      ) : null}
    </div>
  );
}
