import { Navigate, Route, Routes } from "react-router-dom";
import { AuthGate } from "../features/auth/AuthGate";
import { LoginPage } from "../features/auth/LoginPage";
import { PocPage } from "../features/dev/PocPage";
import { DownloadsPage } from "../features/downloads/DownloadsPage";
import { FavoritesPage } from "../features/favorites/FavoritesPage";
import { HistoryPage } from "../features/history/HistoryPage";
import { DetailPage } from "../features/library/DetailPage";
import { LibraryPage } from "../features/library/LibraryPage";
import { OfflinePage } from "../features/offline/OfflinePage";
import { ReaderPage } from "../features/reader/ReaderPage";
import { SettingsPage } from "../features/settings/SettingsPage";
import { AppLayout } from "./AppLayout";
import { pocEnabled } from "./config";

export function AppRoutes() {
  return (
    <Routes>
      <Route element={<AuthGate />}>
        <Route path="login" element={<LoginPage />} />
        <Route element={<AppLayout />}>
          <Route index element={<Navigate to="/library" replace />} />
          <Route path="library" element={<LibraryPage />} />
          <Route path="library/:id" element={<DetailPage />} />
          <Route path="reader/:chapterId" element={<ReaderPage />} />
          <Route path="offline" element={<OfflinePage />} />
          <Route path="offline/:chapterId" element={<ReaderPage offline />} />
          <Route path="downloads" element={<DownloadsPage />} />
          <Route path="history" element={<HistoryPage />} />
          <Route path="favorites" element={<FavoritesPage />} />
          <Route path="settings" element={<SettingsPage />} />
          {pocEnabled ? <Route path="dev/poc" element={<PocPage />} /> : null}
          <Route path="*" element={<Navigate to="/library" replace />} />
        </Route>
      </Route>
    </Routes>
  );
}
