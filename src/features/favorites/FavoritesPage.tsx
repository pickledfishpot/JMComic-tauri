import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState, type FormEvent } from "react";
import { Link } from "react-router-dom";
import { errorMessage } from "../../platform/errors";
import {
  favoriteKeys,
  removeFavorite,
  searchFavorites,
} from "../../platform/favorites";
import { PageHeader } from "../../shared/ui/PageHeader";
import { CatalogCover } from "../library/CatalogCover";

export function FavoritesPage() {
  const queryClient = useQueryClient();
  const [input, setInput] = useState("");
  const [query, setQuery] = useState("");
  const {
    data: page,
    error,
    isLoading,
    isFetching,
  } = useQuery({
    queryKey: favoriteKeys.search(query),
    queryFn: () => searchFavorites(query),
  });
  const removeMutation = useMutation({
    mutationFn: (catalogId: string) => removeFavorite(catalogId),
    onSuccess: () =>
      queryClient.invalidateQueries({ queryKey: favoriteKeys.all }),
  });

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setQuery(input.trim());
  }

  return (
    <div className="page-stack">
      <PageHeader
        eyebrow="Favorites"
        title="收藏"
        description="本地漫画收藏，支持搜索、取消和离线阅读。"
      />

      <form className="catalog-search" onSubmit={handleSubmit} role="search">
        <label htmlFor="favorite-query">搜索收藏</label>
        <div>
          <input
            id="favorite-query"
            value={input}
            onChange={(event) => setInput(event.currentTarget.value)}
            placeholder="漫画标题或作者"
          />
          <button type="submit" disabled={isFetching}>
            {isFetching ? "查询中…" : "搜索"}
          </button>
        </div>
      </form>

      {error ? <p role="alert">{errorMessage(error)}</p> : null}
      {removeMutation.error ? (
        <p role="alert">{errorMessage(removeMutation.error)}</p>
      ) : null}
      {isLoading ? <p className="loading">正在读取收藏…</p> : null}
      {page ? <p className="catalog-total">共 {page.total} 部</p> : null}

      {page?.items.length ? (
        <div className="catalog-grid">
          {page.items.map((item) => (
            <article key={item.catalogId} className="catalog-card">
              <CatalogCover
                key={item.coverId}
                coverId={item.coverId}
                title={item.catalogTitle}
              />
              <div>
                <h2>{item.catalogTitle}</h2>
                <p>{item.author}</p>
                <p className="catalog-id">ID {item.catalogId}</p>
                <div className="favorite-card-actions">
                  <Link to={`/library/${encodeURIComponent(item.catalogId)}`}>
                    查看详情
                  </Link>
                  {item.offlineChapterId ? (
                    <Link
                      to={`/offline/${encodeURIComponent(item.offlineChapterId)}`}
                    >
                      离线阅读
                    </Link>
                  ) : null}
                  <button
                    type="button"
                    onClick={() => removeMutation.mutate(item.catalogId)}
                    disabled={removeMutation.isPending}
                  >
                    取消收藏
                  </button>
                </div>
              </div>
            </article>
          ))}
        </div>
      ) : null}

      {page && !page.items.length ? (
        <section className="empty-state">
          <h2>{page.query ? "没有匹配结果" : "暂无收藏"}</h2>
          <p>
            {page.query
              ? "尝试更换漫画标题或作者关键词。"
              : "可在漫画详情页收藏喜欢的作品。"}
          </p>
        </section>
      ) : null}
    </div>
  );
}
