import { useState } from "react";
import { loadReaderImage } from "../../platform/reader";
import { mockImageUrl } from "../../platform/poc";

interface ReaderImageProps {
  chapterTitle: string;
  pageNumber: number;
  imageId: string;
  eager: boolean;
  offline: boolean;
  onSettled: () => void;
}

export function ReaderImage({
  chapterTitle,
  pageNumber,
  imageId,
  eager,
  offline,
  onSettled,
}: ReaderImageProps) {
  const [retry, setRetry] = useState(0);
  const [pending, setPending] = useState(false);
  const [failed, setFailed] = useState(false);

  const load = async () => {
    setPending(true);
    setFailed(false);
    try {
      const loaded = await loadReaderImage(imageId);
      if (!loaded) throw new Error("reader image is not cached");
      setRetry((current) => current + 1);
    } catch {
      setFailed(true);
      onSettled();
    } finally {
      setPending(false);
    }
  };

  return (
    <>
      <img
        src={`${mockImageUrl(imageId)}${retry ? `?retry=${retry}` : ""}`}
        alt={`${chapterTitle} 第 ${pageNumber} 页`}
        width={720}
        height={960}
        loading={eager ? "eager" : "lazy"}
        decoding="async"
        onLoad={onSettled}
        onError={() => {
          if (offline || retry > 0) {
            setFailed(true);
            onSettled();
          } else {
            void load();
          }
        }}
      />
      {pending ? (
        <span className="reader-image-status">正在加载图片…</span>
      ) : null}
      {failed ? (
        <div className="reader-image-error" role="alert">
          <span>第 {pageNumber} 页加载失败</span>
          <button type="button" onClick={() => void load()} disabled={pending}>
            {pending ? "重试中…" : "重试"}
          </button>
        </div>
      ) : null}
    </>
  );
}
