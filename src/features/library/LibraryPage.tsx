import { useQuery } from "@tanstack/react-query";
import { useState, type FormEvent } from "react";
import { Link } from "react-router-dom";
import { catalogKeys, searchCatalog } from "../../platform/catalog";
import { errorMessage } from "../../platform/errors";
import { mockImageUrl } from "../../platform/poc";
import { PageHeader } from "../../shared/ui/PageHeader";

export function LibraryPage() {
  const [input, setInput] = useState("");
  const [query, setQuery] = useState("");
  const {
    data: page,
    error,
    isLoading,
    isFetching,
  } = useQuery({
    queryKey: catalogKeys.search(query),
    queryFn: () => searchCatalog(query),
  });

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setQuery(input.trim());
  }

  return (
    <div className="page-stack">
      <PageHeader
        eyebrow="Library"
        title="目录搜索"
        description="通过独立 core 查询目录；当前使用可替换的 mock 目录服务。"
      />

      <form className="catalog-search" onSubmit={handleSubmit} role="search">
        <label htmlFor="catalog-query">搜索目录</label>
        <div>
          <input
            id="catalog-query"
            value={input}
            onChange={(event) => setInput(event.currentTarget.value)}
            placeholder="标题、作者或标签"
          />
          <button type="submit" disabled={isFetching}>
            {isFetching ? "查询中…" : "搜索"}
          </button>
        </div>
      </form>

      {error ? <p role="alert">{errorMessage(error)}</p> : null}
      {isLoading ? <p className="loading">正在读取目录…</p> : null}
      {page ? <p className="catalog-total">共 {page.total} 项</p> : null}

      {page?.items.length ? (
        <div className="catalog-grid">
          {page.items.map((item) => (
            <Link
              key={item.id}
              className="catalog-card"
              to={`/library/${encodeURIComponent(item.id)}`}
              aria-label={`查看 ${item.title} 详情`}
            >
              <img
                src={mockImageUrl(item.coverId)}
                alt={`${item.title} 封面`}
              />
              <div>
                <h2>{item.title}</h2>
                <p>{item.author}</p>
                <p className="catalog-id">ID {item.id}</p>
                <ul aria-label="标签">
                  {item.tags.map((tag) => (
                    <li key={tag}>{tag}</li>
                  ))}
                </ul>
              </div>
            </Link>
          ))}
        </div>
      ) : null}

      {page && !page.items.length ? (
        <section className="empty-state">
          <h2>没有匹配结果</h2>
          <p>尝试更换标题、作者或标签关键词。</p>
        </section>
      ) : null}
    </div>
  );
}
