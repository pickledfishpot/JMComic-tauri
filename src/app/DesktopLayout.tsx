import { NavLink } from "react-router-dom";
import { errorMessage } from "../platform/errors";
import { AppOutlet } from "./AppOutlet";
import { pocEnabled } from "./config";
import { primaryNavigation } from "./navigation";
import { useLogout } from "./useLogout";
import { useUiStore } from "./useUiStore";

export function DesktopLayout() {
  const { navCollapsed, toggleNav } = useUiStore();
  const logoutMutation = useLogout();

  return (
    <div className={navCollapsed ? "desktop-app nav-collapsed" : "desktop-app"}>
      <aside className="sidebar">
        <div className="brand">
          <span className="brand-mark">JM</span>
          <span className="brand-name">JMComic Tauri</span>
        </div>

        <nav className="main-nav" aria-label="主导航">
          {primaryNavigation.map((item) => (
            <NavLink
              key={item.to}
              to={item.to}
              title={item.label}
              data-short={item.shortLabel}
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
        <AppOutlet />
      </main>
    </div>
  );
}
