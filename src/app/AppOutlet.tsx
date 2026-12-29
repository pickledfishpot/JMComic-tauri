import { Outlet, useLocation } from "react-router-dom";
import { AppErrorBoundary } from "./AppErrorBoundary";

export function AppOutlet() {
  const location = useLocation();
  return (
    <AppErrorBoundary key={location.pathname}>
      <Outlet />
    </AppErrorBoundary>
  );
}
