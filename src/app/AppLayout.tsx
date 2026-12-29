import { useMutation, useQueryClient } from "@tanstack/react-query";
import { NavLink, Outlet, useLocation, useNavigate } from "react-router-dom";
import { errorMessage } from "../platform/errors";
import { logout, sessionKeys } from "../platform/session";
import { AppErrorBoundary } from "./AppErrorBoundary";
import { pocEnabled } from "./config";
import { useUiStore } from "./useUiStore";

const navigation = [
  { to: "/library", label: "目录搜索" },
  { to: "/offline", label: "本地图库" },
  { to: "/downloads", label: "下载" },
  { to: "/history", label: "最近阅读" },
  { to: "/settings", label: "设置" },
];

export function AppLayout() {
  const location = useLocation();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const { navCollapsed, toggleNav } = useUiStore();
  const logoutMutation = useMutation({
    mutationFn: logout,
    onSuccess: (session) => {
      queryClient.setQueryData(sessionKeys.current, session);
      navigate("/login", { replace: true });
    },
  });

  return (
    <div className={navCollapsed ? "desktop-app nav-collapsed" : "desktop-app"}>
      <aside className="sidebar">
        <div className="brand">
          <span className="brand-mark">JM</span>
          <span className="brand-name">JMComic Tauri</span>
        </div>

        <nav className="main-nav" aria-label="主导航">
          {navigation.map((item) => (
            <NavLink
              key={item.to}
              to={item.to}
              title={item.label}
              data-short={item.label.slice(0, 1)}
            >
              {item.label}
            </NavLink>
          ))}
          {pocEnabled ? (
            <NavLink to="/dev/poc" title="开发 PoC" data-short="P">
              开发 PoC
            </NavLink>
          ) : null}
        </nav>

        <div className="sidebar-footer">
          {logoutMutation.error ? (
            <p role="alert">{errorMessage(logoutMutation.error)}</p>
          ) : null}
          <button
            type="button"
            className="logout-button"
            onClick={() => logoutMutation.mutate()}
            disabled={logoutMutation.isPending}
            title="退出登录"
          >
            {logoutMutation.isPending ? "退出中…" : "退出登录"}
          </button>
          <button
            type="button"
            className="nav-toggle"
            onClick={toggleNav}
            aria-label={navCollapsed ? "展开导航" : "折叠导航"}
          >
            {navCollapsed ? "→" : "←"}
          </button>
        </div>
      </aside>

      <main className="page-content">
        <AppErrorBoundary key={location.pathname}>
          <Outlet />
        </AppErrorBoundary>
      </main>
    </div>
  );
}
