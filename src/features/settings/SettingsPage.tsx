import { useQuery } from "@tanstack/react-query";
import { errorMessage } from "../../platform/errors";
import { getRuntimeInfo, runtimeKeys } from "../../platform/runtime";
import { PageHeader } from "../../shared/ui/PageHeader";

export function SettingsPage() {
  const {
    data: info,
    error,
    isLoading,
  } = useQuery({
    queryKey: runtimeKeys.info,
    queryFn: getRuntimeInfo,
    staleTime: Infinity,
  });

  return (
    <div className="page-stack">
      <PageHeader
        eyebrow="Settings"
        title="设置"
        description="应用运行时与框架信息。"
      />

      {isLoading ? <p className="loading">正在连接 Rust 核心…</p> : null}
      {error ? <p role="alert">{errorMessage(error)}</p> : null}
      {info ? (
        <dl className="runtime-details">
          <div>
            <dt>应用</dt>
            <dd>{info.productName}</dd>
          </div>
          <div>
            <dt>版本</dt>
            <dd>{info.version}</dd>
          </div>
          <div>
            <dt>平台</dt>
            <dd>{info.platform}</dd>
          </div>
          <div>
            <dt>桌面模式</dt>
            <dd>{info.desktop ? "是" : "否"}</dd>
          </div>
        </dl>
      ) : null}
    </div>
  );
}
