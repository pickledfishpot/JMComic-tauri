import { useState } from "react";
import { loadCatalogCover } from "../../platform/catalog";
import { mockImageUrl } from "../../platform/poc";

type CatalogCoverProps = {
  coverId: string;
  title: string;
};

export function CatalogCover({ coverId, title }: CatalogCoverProps) {
  const [retry, setRetry] = useState(0);
  const [pending, setPending] = useState(false);
  const [failed, setFailed] = useState(false);

  async function load() {
    setPending(true);
    setFailed(false);
    try {
      const loaded = await loadCatalogCover(coverId);
      if (!loaded) throw new Error("catalog cover is not cached");
      setRetry((current) => current + 1);
    } catch {
      setFailed(true);
    } finally {
      setPending(false);
    }
  }

  if (!coverId || failed) {
    return (
      <div className="catalog-cover-fallback">
        <div
          className="catalog-cover-placeholder"
          role="img"
          aria-label={`${title} 封面暂不可用`}
        >
          {coverId ? "封面加载失败" : "封面暂不可用"}
        </div>
        {coverId ? (
          <button type="button" onClick={() => void load()} disabled={pending}>
            {pending ? "重试中…" : "重试封面"}
          </button>
        ) : null}
      </div>
    );
  }

  return (
    <>
      <img
        src={`${mockImageUrl(coverId)}${retry ? `?retry=${retry}` : ""}`}
        alt={`${title} 封面`}
        onError={() => {
          if (coverId.startsWith("jm-cover-") && retry === 0) {
            void load();
          } else {
            setFailed(true);
          }
        }}
      />
      {pending ? (
        <span className="catalog-cover-status">正在加载封面…</span>
      ) : null}
    </>
  );
}
