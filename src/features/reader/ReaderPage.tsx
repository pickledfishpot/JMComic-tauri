import { useQuery } from "@tanstack/react-query";
import { Link, useParams } from "react-router-dom";
import { errorMessage } from "../../platform/errors";
import { mockImageUrl } from "../../platform/poc";
import { getReaderChapter, readerKeys } from "../../platform/reader";

export function ReaderPage() {
  const params = useParams();
  const chapterId = params.chapterId ?? "";
  const {
    data: chapter,
    error,
    isLoading,
    isFetching,
    refetch,
  } = useQuery({
    queryKey: readerKeys.chapter(chapterId),
    queryFn: () => getReaderChapter(chapterId),
    enabled: Boolean(chapterId),
  });

  return (
    <div className="page-stack reader-page">
      <Link
        className="back-link"
        to={
          chapter
            ? `/library/${encodeURIComponent(chapter.catalogId)}`
            : "/library"
        }
      >
        {chapter ? "← 返回漫画详情" : "← 返回目录搜索"}
      </Link>

      {isLoading ? <p className="loading">正在读取章节…</p> : null}

      {error ? (
        <section className="error-state">
          <h1>无法加载章节</h1>
          <p role="alert">{errorMessage(error)}</p>
          <button type="button" onClick={() => refetch()} disabled={isFetching}>
            {isFetching ? "重试中…" : "重试"}
          </button>
        </section>
      ) : null}

      {chapter ? (
        <>
          <header className="reader-header">
            <p className="eyebrow">Reader</p>
            <h1>{chapter.title}</h1>
            <p>
              章节 ID {chapter.id} · 共 {chapter.pages.length} 页
            </p>
          </header>

          {chapter.pages.length ? (
            <section className="reader-pages" aria-label="漫画页面">
              {chapter.pages.map((page, index) => (
                <figure key={page.id}>
                  <img
                    src={mockImageUrl(page.imageId)}
                    alt={`${chapter.title} 第 ${index + 1} 页`}
                    loading={index === 0 ? "eager" : "lazy"}
                    decoding="async"
                  />
                  <figcaption>
                    第 {index + 1} / {chapter.pages.length} 页
                  </figcaption>
                </figure>
              ))}
            </section>
          ) : (
            <section className="empty-state">
              <h2>本章节暂无图片</h2>
              <p>可以返回详情选择其他章节。</p>
            </section>
          )}

          <nav className="reader-navigation" aria-label="章节导航">
            {chapter.previousChapter ? (
              <Link
                to={`/reader/${encodeURIComponent(chapter.previousChapter.id)}`}
              >
                ← 上一章：{chapter.previousChapter.title}
              </Link>
            ) : (
              <span aria-disabled="true">已经是第一章</span>
            )}
            {chapter.nextChapter ? (
              <Link
                to={`/reader/${encodeURIComponent(chapter.nextChapter.id)}`}
              >
                下一章：{chapter.nextChapter.title} →
              </Link>
            ) : (
              <span aria-disabled="true">已经是最后一章</span>
            )}
          </nav>
        </>
      ) : null}
    </div>
  );
}
