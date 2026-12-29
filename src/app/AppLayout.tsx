import { useQuery } from "@tanstack/react-query";
import { errorMessage } from "../platform/errors";
import { getRuntimeInfo, runtimeKeys } from "../platform/runtime";
import { DesktopLayout } from "./DesktopLayout";
import { MobileLayout } from "./MobileLayout";

export function AppLayout() {
  const {
    data: info,
    error,
    isLoading,
    isFetching,
    refetch,
  } = useQuery({
    queryKey: runtimeKeys.info,
    queryFn: getRuntimeInfo,
    staleTime: Infinity,
  });

  if (isLoading) {
    return <p className="auth-loading">正在加载应用布局…</p>;
  }
  if (error) {
    return (
      <div className="layout-error">
        <section className="error-state">
          <h1>无法确定应用布局</h1>
          <p role="alert">{errorMessage(error)}</p>
          <button type="button" onClick={() => refetch()} disabled={isFetching}>
            {isFetching ? "重试中…" : "重试"}
          </button>
        </section>
      </div>
    );
  }
  if (!info) return null;
  return info.desktop ? <DesktopLayout /> : <MobileLayout />;
}
