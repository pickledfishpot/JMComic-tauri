import { NavLink, useLocation } from "react-router-dom";
import { errorMessage } from "../platform/errors";
import { AppOutlet } from "./AppOutlet";
import { primaryNavigation } from "./navigation";
import { useLogout } from "./useLogout";

export function MobileLayout() {
  const location = useLocation();
  const logoutMutation = useLogout();
  const immersive =
    /^\/reader\/.+/.test(location.pathname) ||
    /^\/offline\/.+/.test(location.pathname);

  return (
    <div className={immersive ? "mobile-app mobile-immersive" : "mobile-app"}>
      {!immersive ? (
        <header className="mobile-topbar">
          <div className="mobile-brand">
            <span className="brand-mark">JM</span>
            <span>JMComic</span>
          </div>
          <button
            type="button"
            className="mobile-logout"
            onClick={() => logoutMutation.mutate()}
            disabled={logoutMutation.isPending}
            aria-label="退出登录"
          >
            {logoutMutation.isPending ? "退出中…" : "退出"}
          </button>
        </header>
      ) : null}

      <main className="mobile-page-content">
        {logoutMutation.error ? (
          <p role="alert">{errorMessage(logoutMutation.error)}</p>
        ) : null}
        <AppOutlet />
      </main>

      {!immersive ? (
        <nav className="mobile-bottom-nav" aria-label="移动端主导航">
          {primaryNavigation.map((item) => (
            <NavLink
              key={item.to}
              to={item.to}
              aria-label={item.label}
              className={({ isActive }) =>
                isActive ? "mobile-nav-link active" : "mobile-nav-link"
              }
            >
              <span className="mobile-nav-icon" aria-hidden="true">
                {item.shortLabel}
              </span>
              <span>{item.mobileLabel}</span>
            </NavLink>
          ))}
        </nav>
      ) : null}
    </div>
  );
}
