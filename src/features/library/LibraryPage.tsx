import { useQuery } from "@tanstack/react-query";
import { useState, type FormEvent } from "react";
import { Link } from "react-router-dom";
import { catalogKeys, searchCatalog } from "../../platform/catalog";
import { errorMessage } from "../../platform/errors";
import { PageHeader } from "../../shared/ui/PageHeader";
import { CatalogCover } from "./CatalogCover";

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
        title="搜索"
        description="通过共享 Rust core 查询漫画目录与章节。"
      />

      <form className="catalog-search" onSubmit={handleSubmit} role="search">
        <label htmlFor="catalog-query">搜索漫画</label>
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
      {page && (page.query || page.total > 0) ? (
        <p className="catalog-total">共 {page.total} 项</p>
      ) : null}

      {page?.items.length ? (
        <div className="catalog-grid">
          {page.items.map((item) => (
            <Link
              key={item.id}
              className="catalog-card"
              to={`/library/${encodeURIComponent(item.id)}`}
              aria-label={`查看 ${item.title} 详情`}
            >
              <CatalogCover
                key={item.coverId}
                coverId={item.coverId}
                title={item.title}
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
          <h2>{page.query ? "没有匹配结果" : "输入关键词开始搜索"}</h2>
          <p>
            {page.query
              ? "尝试更换标题、作者或标签关键词。"
              : "输入漫画标题、作者或标签开始搜索。"}
          </p>
        </section>
      ) : null}
    </div>
  );
}
