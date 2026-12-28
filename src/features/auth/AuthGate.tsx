import { useQuery } from "@tanstack/react-query";
import { Navigate, Outlet, useLocation } from "react-router-dom";
import { errorMessage } from "../../platform/errors";
import { getSession, sessionKeys } from "../../platform/session";

export function AuthGate() {
  const location = useLocation();
  const {
    data: session,
    error,
    isLoading,
    refetch,
    isRefetching,
  } = useQuery({
    queryKey: sessionKeys.current,
    queryFn: getSession,
  });

  if (isLoading) {
    return <p className="auth-loading">正在恢复登录状态…</p>;
  }

  if (error) {
    return (
      <section className="error-state" role="alert">
        <h1>无法恢复登录状态</h1>
        <p>{errorMessage(error)}</p>
        <button type="button" onClick={() => refetch()} disabled={isRefetching}>
          重试
        </button>
      </section>
    );
  }

  if (!session?.authenticated && location.pathname !== "/login") {
    return <Navigate to="/login" replace state={{ from: location.pathname }} />;
  }

  if (session?.authenticated && location.pathname === "/login") {
    return <Navigate to="/library" replace />;
  }

  return <Outlet />;
}
