import { NavLink, Outlet, useLocation } from "react-router-dom";
import { AppErrorBoundary } from "./AppErrorBoundary";
import { pocEnabled } from "./config";
import { useUiStore } from "./useUiStore";

const navigation = [
  { to: "/library", label: "本地图库" },
  { to: "/downloads", label: "下载" },
  { to: "/settings", label: "设置" },
];

export function AppLayout() {
  const location = useLocation();
  const { navCollapsed, toggleNav } = useUiStore();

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

        <button
          type="button"
          className="nav-toggle"
          onClick={toggleNav}
          aria-label={navCollapsed ? "展开导航" : "折叠导航"}
        >
          {navCollapsed ? "→" : "←"}
        </button>
      </aside>

      <main className="page-content">
        <AppErrorBoundary key={location.pathname}>
          <Outlet />
        </AppErrorBoundary>
      </main>
    </div>
  );
}
