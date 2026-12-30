import { useQuery } from "@tanstack/react-query";
import { Link, useParams, useSearchParams } from "react-router-dom";
import type { CSSProperties } from "react";
import { errorMessage } from "../../platform/errors";
import { getOfflineChapter, offlineKeys } from "../../platform/offline";
import { getReaderChapter, readerKeys } from "../../platform/reader";
import { ReaderImage } from "./ReaderImage";
import { useReadingProgress } from "./useReadingProgress";
import { useReaderPrefetch } from "./useReaderPrefetch";
import { useReaderZoom, useReaderZoomShortcuts } from "./useReaderZoom";

export function ReaderPage({ offline = false }: { offline?: boolean }) {
  const params = useParams();
  const [searchParams] = useSearchParams();
  const chapterId = params.chapterId ?? "";
  const catalogId = offline
    ? undefined
    : (searchParams.get("catalogId") ?? undefined);
  const readerBase = offline ? "/offline" : "/reader";
  const {
    data: chapter,
    error,
    isLoading,
    isFetching,
    refetch,
  } = useQuery({
    queryKey: offline
      ? offlineKeys.chapter(chapterId)
      : readerKeys.chapter(chapterId, catalogId),
    queryFn: () =>
      offline
        ? getOfflineChapter(chapterId)
        : getReaderChapter(chapterId, catalogId),
    enabled: Boolean(chapterId),
  });
  const {
    setPageElement,
    notifyPageLoaded,
    currentPage,
    restorePageId,
    progressError,
    saveError,
  } = useReadingProgress(chapter);
  useReaderPrefetch(chapter, currentPage, offline);
  const zoom = useReaderZoom((state) => state.zoom);
  const setZoom = useReaderZoom((state) => state.setZoom);
  const zoomIn = useReaderZoom((state) => state.zoomIn);
  const zoomOut = useReaderZoom((state) => state.zoomOut);
  useReaderZoomShortcuts(Boolean(chapter?.pages.length));
  const readerZoomStyle = {
    "--reader-page-width": zoom === "fit" ? "100%" : `${720 * (zoom / 100)}px`,
  } as CSSProperties;

  function chapterLocation(id: string) {
    const path = `${readerBase}/${encodeURIComponent(id)}`;
    return offline || !chapter
      ? path
      : `${path}?catalogId=${encodeURIComponent(chapter.catalogId)}`;
  }

  return (
    <div className="page-stack reader-page">
      <Link
        className="back-link"
        to={
          offline
            ? "/offline"
            : chapter
              ? `/library/${encodeURIComponent(chapter.catalogId)}`
              : "/library"
        }
      >
        {offline ? "← 返回本地图库" : chapter ? "← 返回漫画详情" : "← 返回搜索"}
      </Link>

      {isLoading ? (
        <p className="loading">
          {offline ? "正在读取离线章节…" : "正在读取章节…"}
        </p>
      ) : null}

      {progressError ? (
        <p role="alert">阅读进度读取失败：{errorMessage(progressError)}</p>
      ) : null}
      {saveError ? (
        <p role="alert">阅读进度保存失败，将在继续滚动时重试。</p>
      ) : null}

      {error ? (
        <section className="error-state">
          <h1>{offline ? "无法加载离线章节" : "无法加载章节"}</h1>
          <p role="alert">{errorMessage(error)}</p>
          <button type="button" onClick={() => refetch()} disabled={isFetching}>
            {isFetching ? "重试中…" : "重试"}
          </button>
        </section>
      ) : null}

      {chapter ? (
        <>
          <header className="reader-header">
            <p className="eyebrow">{offline ? "Offline reader" : "Reader"}</p>
            <h1>{chapter.title}</h1>
            <p>
              {chapter.catalogTitle} · {chapter.author}
            </p>
            <p>
              章节 ID {chapter.id} · 共 {chapter.pages.length} 页
            </p>
          </header>

          {chapter.pages.length ? (
            <>
              <div
                className="reader-controls"
                role="group"
                aria-label="阅读缩放"
              >
                <button
                  type="button"
                  onClick={zoomOut}
                  disabled={zoom === 50}
                  aria-label="缩小"
                >
                  −
                </button>
                <output aria-live="polite">
                  {zoom === "fit" ? "适应宽度" : `${zoom}%`}
                </output>
                <button
                  type="button"
                  onClick={zoomIn}
                  disabled={zoom === 200}
                  aria-label="放大"
                >
                  +
                </button>
                <button
                  type="button"
                  onClick={() => setZoom("fit")}
                  aria-pressed={zoom === "fit"}
                >
                  适应宽度
                </button>
                <button
                  type="button"
                  onClick={() => setZoom(100)}
                  aria-pressed={zoom === 100}
                >
                  100%
                </button>
              </div>
              <section
                className="reader-pages"
                aria-label="漫画页面"
                style={readerZoomStyle}
              >
                {chapter.pages.map((page, index) => (
                  <figure
                    key={page.id}
                    ref={(node) => setPageElement(page.id, node)}
                    data-page-id={page.id}
                    data-page-index={index + 1}
                  >
                    <ReaderImage
                      chapterTitle={chapter.title}
                      pageNumber={index + 1}
                      imageId={page.imageId}
                      eager={index === 0 || page.id === restorePageId}
                      offline={offline}
                      onSettled={() => notifyPageLoaded(page.id)}
                    />
                    <figcaption>
                      第 {index + 1} / {chapter.pages.length} 页
                    </figcaption>
                  </figure>
                ))}
              </section>
            </>
          ) : (
            <section className="empty-state">
              <h2>本章节暂无图片</h2>
              <p>
                {offline
                  ? "可以返回本地图库选择其他章节。"
                  : "可以返回详情选择其他章节。"}
              </p>
            </section>
          )}

          <nav className="reader-navigation" aria-label="章节导航">
            {chapter.previousChapter ? (
              <Link to={chapterLocation(chapter.previousChapter.id)}>
                ← 上一章：{chapter.previousChapter.title}
              </Link>
            ) : (
              <span aria-disabled="true">已经是第一章</span>
            )}
            {chapter.nextChapter ? (
              <Link to={chapterLocation(chapter.nextChapter.id)}>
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
