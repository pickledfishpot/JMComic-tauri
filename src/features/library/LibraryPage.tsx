import { useQuery } from "@tanstack/react-query";
import { useState, type ChangeEvent, type FormEvent } from "react";
import { Link } from "react-router-dom";
import {
  catalogKeys,
  searchCatalog,
  type CatalogSort,
} from "../../platform/catalog";
import { errorMessage } from "../../platform/errors";
import { PageHeader } from "../../shared/ui/PageHeader";
import { CatalogCover } from "./CatalogCover";

const sortOptions: { value: CatalogSort; label: string }[] = [
  { value: "latest", label: "最新" },
  { value: "most_viewed", label: "最多观看" },
  { value: "most_images", label: "最多图片" },
  { value: "most_liked", label: "最多爱心" },
];

export function LibraryPage() {
  const [input, setInput] = useState("");
  const [query, setQuery] = useState("");
  const [pageNumber, setPageNumber] = useState(1);
  const [sort, setSort] = useState<CatalogSort>("latest");
  const [firstPageSize, setFirstPageSize] = useState(0);
  const {
    data: page,
    error,
    isLoading,
    isFetching,
  } = useQuery({
    queryKey: catalogKeys.search(query, pageNumber, sort),
    queryFn: async () => {
      const result = await searchCatalog(query, pageNumber, sort);
      if (pageNumber === 1) {
        setFirstPageSize(result.items.length);
      }
      return result;
    },
    placeholderData: (previous) => previous,
  });
  const totalPages =
    page && firstPageSize > 0
      ? Math.max(1, Math.ceil(page.total / firstPageSize))
      : 1;

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setPageNumber(1);
    setQuery(input.trim());
  }

  function handleSortChange(event: ChangeEvent<HTMLSelectElement>) {
    setSort(event.currentTarget.value as CatalogSort);
    setPageNumber(1);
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

      <div className="catalog-sort">
        <label htmlFor="catalog-sort">排序方式</label>
        <select id="catalog-sort" value={sort} onChange={handleSortChange}>
          {sortOptions.map((option) => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </select>
      </div>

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

      {page && totalPages > 1 ? (
        <nav className="catalog-pagination" aria-label="搜索分页">
          <button
            type="button"
            onClick={() => setPageNumber((current) => Math.max(1, current - 1))}
            disabled={pageNumber === 1 || isFetching}
          >
            上一页
          </button>
          <span>
            第 {pageNumber} / {totalPages} 页
          </span>
          <button
            type="button"
            onClick={() => setPageNumber((current) => current + 1)}
            disabled={
              pageNumber >= totalPages || isFetching || !page.items.length
            }
          >
            下一页
          </button>
        </nav>
      ) : null}
    </div>
  );
}
