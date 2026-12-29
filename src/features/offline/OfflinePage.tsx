import { useQuery } from "@tanstack/react-query";
import { useState, type FormEvent } from "react";
import { Link } from "react-router-dom";
import { errorMessage } from "../../platform/errors";
import { offlineKeys, searchOffline } from "../../platform/offline";
import { mockImageUrl } from "../../platform/poc";
import { PageHeader } from "../../shared/ui/PageHeader";

export function OfflinePage() {
  const [input, setInput] = useState("");
  const [query, setQuery] = useState("");
  const {
    data: page,
    error,
    isLoading,
    isFetching,
  } = useQuery({
    queryKey: offlineKeys.search(query),
    queryFn: () => searchOffline(query),
  });

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setQuery(input.trim());
  }

  return (
    <div className="page-stack">
      <PageHeader
        eyebrow="Offline library"
        title="本地图库"
        description="仅展示应用内已完成且文件完整的章节，不扫描其他文件夹。"
      />

      <form className="catalog-search" onSubmit={handleSubmit} role="search">
        <label htmlFor="offline-query">搜索本地图库</label>
        <div>
          <input
            id="offline-query"
            value={input}
            onChange={(event) => setInput(event.currentTarget.value)}
            placeholder="漫画、作者或章节标题"
          />
          <button type="submit" disabled={isFetching}>
            {isFetching ? "查询中…" : "搜索"}
          </button>
        </div>
      </form>

      {error ? <p role="alert">{errorMessage(error)}</p> : null}
      {isLoading ? <p className="loading">正在读取本地图库…</p> : null}
      {page ? <p className="catalog-total">共 {page.total} 章</p> : null}

      {page?.items.length ? (
        <div className="catalog-grid">
          {page.items.map((item) => (
            <Link
              key={item.chapterId}
              className="catalog-card"
              to={`/offline/${encodeURIComponent(item.chapterId)}`}
              aria-label={`离线阅读 ${item.title}`}
            >
              <img
                src={mockImageUrl(item.coverImageId)}
                alt={`${item.title} 首页`}
              />
              <div>
                <h2>{item.catalogTitle}</h2>
                <p>{item.title}</p>
                <p>{item.author}</p>
                <p className="catalog-id">
                  {item.pageCount} 页 · ID {item.chapterId}
                </p>
              </div>
            </Link>
          ))}
        </div>
      ) : null}

      {page && !page.items.length ? (
        <section className="empty-state">
          <h2>{page.query ? "没有匹配结果" : "暂无可离线阅读的章节"}</h2>
          <p>
            {page.query
              ? "尝试更换漫画、作者或章节标题关键词。"
              : "请先在目录搜索的漫画详情中完成章节下载。"}
          </p>
        </section>
      ) : null}
    </div>
  );
}
