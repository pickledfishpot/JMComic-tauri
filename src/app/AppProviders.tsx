import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { useState, type ReactNode } from "react";
import { HashRouter } from "react-router-dom";
import { DownloadEventsProvider } from "../features/downloads/DownloadEventsProvider";
import { AppErrorBoundary } from "./AppErrorBoundary";

export function AppProviders({ children }: { children: ReactNode }) {
  const [queryClient] = useState(
    () =>
      new QueryClient({
        defaultOptions: {
          queries: {
            retry: false,
            refetchOnWindowFocus: false,
          },
          mutations: {
            retry: false,
          },
        },
      }),
  );

  return (
    <QueryClientProvider client={queryClient}>
      <HashRouter>
        <DownloadEventsProvider>
          <AppErrorBoundary>{children}</AppErrorBoundary>
        </DownloadEventsProvider>
      </HashRouter>
    </QueryClientProvider>
  );
}
