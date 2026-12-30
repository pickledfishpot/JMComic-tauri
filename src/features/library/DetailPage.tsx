import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useParams } from "react-router-dom";
import { catalogKeys, getCatalogDetail } from "../../platform/catalog";
import { chapterDownloadKeys, downloadChapter } from "../../platform/downloads";
import { errorMessage } from "../../platform/errors";
import {
  addFavorite,
  favoriteKeys,
  getFavorite,
  removeFavorite,
} from "../../platform/favorites";
import { CatalogCover } from "./CatalogCover";

export function DetailPage() {
  const params = useParams();
  const id = params.id ?? "";
  const {
    data: detail,
    error,
    isLoading,
    isFetching,
    refetch,
  } = useQuery({
    queryKey: catalogKeys.detail(id),
    queryFn: () => getCatalogDetail(id),
    enabled: Boolean(id),
  });
  const queryClient = useQueryClient();
  const downloadMutation = useMutation({
    mutationFn: (chapterId: string) => downloadChapter(chapterId, id),
    onSuccess: () =>
      queryClient.invalidateQueries({
        queryKey: chapterDownloadKeys.snapshot,
      }),
  });
  const { data: favorite, error: favoriteError } = useQuery({
    queryKey: favoriteKeys.current(id),
    queryFn: () => getFavorite(id),
    enabled: Boolean(id),
  });
  const favoriteMutation = useMutation({
    mutationFn: async () => {
      if (!detail) throw new Error("漫画详情尚未加载");
      if (favorite) {
        await removeFavorite(id);
        return null;
      }
      return addFavorite({
        catalogId: detail.id,
        catalogTitle: detail.title,
        author: detail.author,
        coverId: detail.coverId,
      });
    },
    onSuccess: () =>
      queryClient.invalidateQueries({ queryKey: favoriteKeys.all }),
  });

  return (
    <div className="page-stack">
      <Link className="back-link" to="/library">
        ← 返回搜索
      </Link>

      {isLoading ? <p className="loading">正在读取漫画详情…</p> : null}

      {error ? (
        <section className="error-state">
          <h1>无法加载漫画详情</h1>
          <p role="alert">{errorMessage(error)}</p>
          <button type="button" onClick={() => refetch()} disabled={isFetching}>
            {isFetching ? "重试中…" : "重试"}
          </button>
        </section>
      ) : null}

      {detail ? (
        <>
          <header className="catalog-detail">
            <CatalogCover
              key={detail.coverId}
              coverId={detail.coverId}
              title={detail.title}
            />
            <div>
              <p className="eyebrow">Catalog detail</p>
              <h1>{detail.title}</h1>
              <p className="detail-author">{detail.author}</p>
              <p className="catalog-id">ID {detail.id}</p>
              <ul className="detail-tags" aria-label="标签">
                {detail.tags.map((tag) => (
                  <li key={tag}>{tag}</li>
                ))}
              </ul>
              <button
                className="favorite-toggle"
                type="button"
                onClick={() => favoriteMutation.mutate()}
                disabled={favoriteMutation.isPending}
              >
                {favoriteMutation.isPending
                  ? "提交中…"
                  : favorite
                    ? "取消收藏"
                    : "收藏"}
              </button>
            </div>
          </header>

          {favoriteError ? (
            <p role="alert">{errorMessage(favoriteError)}</p>
          ) : null}
          {favoriteMutation.error ? (
            <p role="alert">{errorMessage(favoriteMutation.error)}</p>
          ) : null}

          <section
            className="detail-description"
            aria-labelledby="detail-summary"
          >
            <h2 id="detail-summary">简介</h2>
            <p>{detail.description}</p>
          </section>

          <section className="detail-chapters" aria-labelledby="chapter-list">
            <div className="chapter-heading">
              <h2 id="chapter-list">章节</h2>
              <span>共 {detail.chapters.length} 话</span>
            </div>

            {detail.chapters.length ? (
              <ol className="chapter-list">
                {detail.chapters.map((chapter, index) => (
                  <li key={chapter.id}>
                    <Link
                      className="chapter-link"
                      to={`/reader/${encodeURIComponent(chapter.id)}?catalogId=${encodeURIComponent(id)}`}
                      aria-label={`阅读 ${chapter.title}`}
                    >
                      <span className="chapter-number" aria-hidden="true">
                        {String(index + 1).padStart(2, "0")}
                      </span>
                      <div>
                        <h3>{chapter.title}</h3>
                        <p>ID {chapter.id}</p>
                      </div>
                    </Link>
                    <button
                      className="chapter-download"
                      type="button"
                      onClick={() => downloadMutation.mutate(chapter.id)}
                      disabled={downloadMutation.isPending}
                      title="下载本章节"
                    >
                      {downloadMutation.isPending &&
                      downloadMutation.variables === chapter.id
                        ? "提交中…"
                        : "下载"}
                    </button>
                  </li>
                ))}
              </ol>
            ) : (
              <div className="empty-state">
                <h3>暂无章节</h3>
                <p>当前漫画没有可展示的章节。</p>
              </div>
            )}
          </section>

          {downloadMutation.error ? (
            <p role="alert">{errorMessage(downloadMutation.error)}</p>
          ) : null}
          {downloadMutation.data ? (
            <p className="download-feedback" role="status">
              {downloadMutation.data.status === "completed"
                ? `章节已下载：${downloadMutation.data.title}`
                : downloadMutation.data.status === "queued"
                  ? `已加入下载队列：${downloadMutation.data.title}`
                  : `下载任务已提交：${downloadMutation.data.title}`}
            </p>
          ) : null}
        </>
      ) : null}
    </div>
  );
}
