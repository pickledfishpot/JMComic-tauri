import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import {
  READER_ZOOM_STORAGE_KEY,
  useReaderZoom,
} from "./features/reader/useReaderZoom";
import {
  getCatalogDetail,
  loadCatalogCover,
  searchCatalog,
} from "./platform/catalog";
import {
  cancelChapterDownload,
  deleteChapterDownload,
  downloadChapter,
  getChapterDownloads,
  onChapterDownloadProgress,
  pauseChapterDownload,
  resumeChapterDownload,
} from "./platform/downloads";
import { getOfflineChapter, searchOffline } from "./platform/offline";
import {
  addFavorite,
  getFavorite,
  removeFavorite,
  searchFavorites,
} from "./platform/favorites";
import {
  getPocSnapshot,
  mockImageUrl,
  onDownloadProgress,
} from "./platform/poc";
import {
  getReadingProgress,
  getRecentReading,
  saveReadingProgress,
} from "./platform/progress";
import {
  clearReaderCache,
  getReaderCacheUsage,
  getReaderChapter,
  getReaderPrefetchPlan,
  loadReaderImage,
  prefetchReaderImage,
} from "./platform/reader";
import { getRuntimeInfo } from "./platform/runtime";
import { getSession, login, logout } from "./platform/session";

vi.mock("./platform/runtime", () => ({
  getRuntimeInfo: vi.fn(),
  runtimeKeys: { info: ["runtime", "info"] },
}));

vi.mock("./platform/favorites", () => ({
  addFavorite: vi.fn(),
  getFavorite: vi.fn(),
  removeFavorite: vi.fn(),
  searchFavorites: vi.fn(),
  favoriteKeys: {
    all: ["favorites"],
    current: (id: string) => ["favorites", "current", id],
    search: (query: string) => ["favorites", "search", query],
  },
}));

vi.mock("./platform/offline", () => ({
  getOfflineChapter: vi.fn(),
  searchOffline: vi.fn(),
  offlineKeys: {
    search: (query: string) => ["offline", "search", query],
    chapter: (id: string) => ["offline", "chapter", id],
  },
}));

vi.mock("./platform/poc", () => ({
  cancelDownload: vi.fn(),
  getPocSnapshot: vi.fn(),
  mockImageUrl: vi.fn(),
  onDownloadProgress: vi.fn(),
  refreshCatalog: vi.fn(),
  startDownload: vi.fn(),
}));

vi.mock("./platform/catalog", () => ({
  searchCatalog: vi.fn(),
  getCatalogDetail: vi.fn(),
  loadCatalogCover: vi.fn(),
  catalogKeys: {
    search: (query: string, page = 1, sort = "latest") => [
      "catalog",
      "search",
      query,
      page,
      sort,
    ],
    detail: (id: string) => ["catalog", "detail", id],
  },
}));

vi.mock("./platform/downloads", () => ({
  cancelChapterDownload: vi.fn(),
  deleteChapterDownload: vi.fn(),
  downloadChapter: vi.fn(),
  getChapterDownloads: vi.fn(),
  onChapterDownloadProgress: vi.fn(),
  pauseChapterDownload: vi.fn(),
  resumeChapterDownload: vi.fn(),
  chapterDownloadKeys: { snapshot: ["chapter-downloads", "snapshot"] },
}));

vi.mock("./platform/progress", () => ({
  getReadingProgress: vi.fn(),
  getRecentReading: vi.fn(),
  saveReadingProgress: vi.fn(),
  readingKeys: {
    current: (id: string) => ["reading", "progress", id],
    recent: ["reading", "recent"],
  },
}));

vi.mock("./platform/reader", () => ({
  clearReaderCache: vi.fn(),
  getReaderCacheUsage: vi.fn(),
  getReaderChapter: vi.fn(),
  getReaderPrefetchPlan: vi.fn(),
  loadReaderImage: vi.fn(),
  prefetchReaderImage: vi.fn(),
  readerKeys: {
    chapter: (id: string) => ["reader", "chapter", id],
    cacheUsage: ["reader", "cache", "usage"],
  },
}));

vi.mock("./platform/session", () => ({
  getSession: vi.fn(),
  login: vi.fn(),
  logout: vi.fn(),
  sessionKeys: { current: ["session", "current"] },
}));

const mockedGetRuntimeInfo = vi.mocked(getRuntimeInfo);
const mockedGetPocSnapshot = vi.mocked(getPocSnapshot);
const mockedOnDownloadProgress = vi.mocked(onDownloadProgress);
const mockedMockImageUrl = vi.mocked(mockImageUrl);
const mockedGetSession = vi.mocked(getSession);
const mockedLogin = vi.mocked(login);
const mockedLogout = vi.mocked(logout);
const mockedSearchCatalog = vi.mocked(searchCatalog);
const mockedGetCatalogDetail = vi.mocked(getCatalogDetail);
const mockedLoadCatalogCover = vi.mocked(loadCatalogCover);
const mockedGetReaderChapter = vi.mocked(getReaderChapter);
const mockedGetReaderPrefetchPlan = vi.mocked(getReaderPrefetchPlan);
const mockedPrefetchReaderImage = vi.mocked(prefetchReaderImage);
const mockedLoadReaderImage = vi.mocked(loadReaderImage);
const mockedGetReaderCacheUsage = vi.mocked(getReaderCacheUsage);
const mockedClearReaderCache = vi.mocked(clearReaderCache);
const mockedGetChapterDownloads = vi.mocked(getChapterDownloads);
const mockedDownloadChapter = vi.mocked(downloadChapter);
const mockedCancelChapterDownload = vi.mocked(cancelChapterDownload);
const mockedDeleteChapterDownload = vi.mocked(deleteChapterDownload);
const mockedPauseChapterDownload = vi.mocked(pauseChapterDownload);
const mockedResumeChapterDownload = vi.mocked(resumeChapterDownload);
const mockedOnChapterDownloadProgress = vi.mocked(onChapterDownloadProgress);
const mockedSearchOffline = vi.mocked(searchOffline);
const mockedGetOfflineChapter = vi.mocked(getOfflineChapter);
const mockedAddFavorite = vi.mocked(addFavorite);
const mockedGetFavorite = vi.mocked(getFavorite);
const mockedRemoveFavorite = vi.mocked(removeFavorite);
const mockedSearchFavorites = vi.mocked(searchFavorites);
const mockedGetReadingProgress = vi.mocked(getReadingProgress);
const mockedGetRecentReading = vi.mocked(getRecentReading);
const mockedSaveReadingProgress = vi.mocked(saveReadingProgress);

const authenticatedSession = {
  authenticated: true,
  user: { id: "mock-user", username: "demo" },
};
const anonymousSession = { authenticated: false, user: null };
const tauriDetail = {
  id: "100002",
  title: "Tauri Field Guide",
  author: "WebView Team",
  coverId: "mock-cover",
  tags: ["tauri", "desktop"],
  description: "Mock catalog detail",
  chapters: [
    { id: "100002-chapter-001", title: "Typed commands" },
    { id: "100002-chapter-002", title: "Async transports" },
  ],
};
const typedCommandsChapter = {
  id: "100002-chapter-001",
  catalogId: "100002",
  catalogTitle: "Tauri Field Guide",
  author: "WebView Team",
  title: "Typed commands",
  pages: [
    {
      id: "100002-chapter-001-page-001",
      imageId: "reader-100002-chapter-001-page-001",
    },
    {
      id: "100002-chapter-001-page-002",
      imageId: "reader-100002-chapter-001-page-002",
    },
  ],
  previousChapter: null,
  nextChapter: {
    id: "100002-chapter-002",
    title: "Async transports",
  },
};
const asyncTransportsChapter = {
  id: "100002-chapter-002",
  catalogId: "100002",
  catalogTitle: "Tauri Field Guide",
  author: "WebView Team",
  title: "Async transports",
  pages: [],
  previousChapter: {
    id: "100002-chapter-001",
    title: "Typed commands",
  },
  nextChapter: null,
};
const completedDownloadTask = {
  taskId: "100002-chapter-001",
  catalogId: "100002",
  chapterId: "100002-chapter-001",
  title: "Typed commands",
  status: "completed" as const,
  totalPages: 3,
  completedPages: 3,
};
const readingProgress = {
  chapterId: "100002-chapter-001",
  catalogId: "100002",
  catalogTitle: "Tauri Field Guide",
  author: "WebView Team",
  title: "Typed commands",
  pageIndex: 2,
  pageCount: 2,
  updatedAt: 100,
  offlineAvailable: true,
};
const favoriteItem = {
  catalogId: "100002",
  catalogTitle: "Tauri Field Guide",
  author: "WebView Team",
  coverId: "mock-cover",
  createdAt: 100,
  offlineChapterId: "100002-chapter-001",
};

describe("desktop application", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  beforeEach(() => {
    window.location.hash = "";
    window.localStorage.clear();
    useReaderZoom.setState({ zoom: "fit" });
    vi.resetAllMocks();
    mockedGetRuntimeInfo.mockResolvedValue({
      productName: "jmcomic-tauri",
      version: "0.1.0",
      platform: "macos",
      desktop: true,
    });
    mockedGetPocSnapshot.mockResolvedValue({ catalog: [], downloads: [] });
    mockedMockImageUrl.mockImplementation(
      (imageId) => `jmimg://localhost/${imageId}`,
    );
    mockedOnDownloadProgress.mockResolvedValue(vi.fn());
    mockedGetSession.mockResolvedValue(authenticatedSession);
    mockedSearchCatalog.mockResolvedValue({ items: [], total: 0, query: "" });
    mockedGetCatalogDetail.mockResolvedValue(tauriDetail);
    mockedLoadCatalogCover.mockResolvedValue(true);
    mockedGetReaderChapter.mockResolvedValue(typedCommandsChapter);
    mockedGetReaderPrefetchPlan.mockImplementation(
      (chapterId, _catalogId, _currentPage, generation) =>
        Promise.resolve({ chapterId, generation, imageIds: [] }),
    );
    mockedPrefetchReaderImage.mockResolvedValue(true);
    mockedLoadReaderImage.mockResolvedValue(true);
    mockedGetReaderCacheUsage.mockResolvedValue({
      imageCount: 0,
      totalBytes: 0,
      maxBytes: 268435456,
    });
    mockedClearReaderCache.mockResolvedValue({
      imageCount: 0,
      totalBytes: 0,
      maxBytes: 268435456,
    });
    mockedSearchOffline.mockResolvedValue({ items: [], total: 0, query: "" });
    mockedGetOfflineChapter.mockResolvedValue(typedCommandsChapter);
    mockedGetFavorite.mockResolvedValue(null);
    mockedSearchFavorites.mockResolvedValue({ items: [], total: 0, query: "" });
    mockedAddFavorite.mockResolvedValue(favoriteItem);
    mockedRemoveFavorite.mockResolvedValue(true);
    mockedGetReadingProgress.mockResolvedValue(null);
    mockedGetRecentReading.mockResolvedValue([]);
    mockedSaveReadingProgress.mockImplementation((input) =>
      Promise.resolve({
        ...input,
        updatedAt: 100,
        offlineAvailable: false,
      }),
    );
    mockedGetChapterDownloads.mockResolvedValue([]);
    mockedOnChapterDownloadProgress.mockResolvedValue(vi.fn());
    mockedDownloadChapter.mockResolvedValue({
      ...completedDownloadTask,
      status: "queued",
      completedPages: 0,
    });
    mockedCancelChapterDownload.mockResolvedValue(undefined);
    mockedDeleteChapterDownload.mockResolvedValue(completedDownloadTask);
    mockedPauseChapterDownload.mockResolvedValue(undefined);
    mockedResumeChapterDownload.mockResolvedValue({
      ...completedDownloadTask,
      status: "queued",
      completedPages: 0,
    });
  });

  it("opens the library by default", async () => {
    render(<App />);

    expect(
      await screen.findByRole("heading", { name: "搜索" }),
    ).toBeInTheDocument();
    expect(
      await screen.findByRole("link", { name: "开发 PoC" }),
    ).toBeInTheDocument();
  });

  it("navigates to settings and loads runtime information", async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("link", { name: "设置" }));

    expect(await screen.findByText("jmcomic-tauri")).toBeInTheDocument();
    expect(screen.getByText("0.1.0")).toBeInTheDocument();
    expect(screen.getByText("macos")).toBeInTheDocument();
    expect(mockedGetRuntimeInfo).toHaveBeenCalledOnce();
  });

  it("shows and clears only the online reader cache", async () => {
    mockedGetReaderCacheUsage.mockResolvedValue({
      imageCount: 3,
      totalBytes: 2048,
      maxBytes: 268435456,
    });
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("link", { name: "设置" }));
    expect(
      await screen.findByText("共 3 张，2.0 KiB / 256.0 MiB"),
    ).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "清理阅读缓存" }));

    expect(await screen.findByRole("status")).toHaveTextContent(
      "阅读缓存已清理，下载与离线数据未受影响。",
    );
    expect(screen.getByText("共 0 张，0 B / 256.0 MiB")).toBeInTheDocument();
    expect(mockedClearReaderCache).toHaveBeenCalledOnce();
  });

  it("shows persisted chapter downloads in the downloads route", async () => {
    mockedGetChapterDownloads.mockResolvedValue([completedDownloadTask]);
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("link", { name: "下载" }));

    expect(
      await screen.findByRole("heading", { name: "Typed commands" }),
    ).toBeInTheDocument();
    expect(screen.getByText("100002-chapter-001")).toBeInTheDocument();
    expect(screen.getByText("3 / 3 页")).toBeInTheDocument();
    expect(screen.getByText("已完成")).toBeInTheDocument();
  });

  it("deletes a completed download only after confirmation", async () => {
    mockedGetChapterDownloads
      .mockResolvedValueOnce([completedDownloadTask])
      .mockResolvedValue([]);
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("link", { name: "下载" }));
    await user.click(await screen.findByRole("button", { name: "删除" }));
    expect(mockedDeleteChapterDownload).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "确认删除" }));
    expect(mockedDeleteChapterDownload).toHaveBeenCalledWith(
      "100002-chapter-001",
    );
    expect(await screen.findByRole("status")).toHaveTextContent(
      "下载任务及本地文件已删除。",
    );
    expect(
      await screen.findByRole("heading", { name: "暂无下载任务" }),
    ).toBeInTheDocument();
  });

  it("queues multiple chapter downloads from catalog details", async () => {
    window.location.hash = "#/library/100002";
    mockedDownloadChapter.mockImplementation((chapterId) =>
      Promise.resolve({
        ...completedDownloadTask,
        taskId: chapterId,
        chapterId,
        title:
          chapterId === "100002-chapter-001"
            ? "Typed commands"
            : "Async transports",
        status: "queued",
        completedPages: 0,
      }),
    );
    const user = userEvent.setup();
    render(<App />);

    const downloadButtons = await screen.findAllByRole("button", {
      name: "下载",
    });
    await user.click(downloadButtons[0]);
    expect(await screen.findByRole("status")).toHaveTextContent(
      "已加入下载队列：Typed commands",
    );

    await user.click(downloadButtons[1]);
    expect(await screen.findByRole("status")).toHaveTextContent(
      "已加入下载队列：Async transports",
    );
    expect(mockedDownloadChapter).toHaveBeenNthCalledWith(
      1,
      "100002-chapter-001",
      "100002",
    );
    expect(mockedDownloadChapter).toHaveBeenNthCalledWith(
      2,
      "100002-chapter-002",
      "100002",
    );
  });

  it("shows queue positions and cancels a pending chapter download", async () => {
    mockedGetChapterDownloads.mockResolvedValue([
      {
        ...completedDownloadTask,
        status: "running",
        completedPages: 1,
      },
      {
        ...completedDownloadTask,
        taskId: "100002-chapter-002",
        chapterId: "100002-chapter-002",
        title: "Async transports",
        status: "queued",
        completedPages: 0,
      },
      {
        ...completedDownloadTask,
        taskId: "100002-chapter-003",
        chapterId: "100002-chapter-003",
        title: "Third chapter",
        status: "queued",
        completedPages: 0,
      },
    ]);
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("link", { name: "下载" }));
    expect(await screen.findByText("排队第 1 位")).toBeInTheDocument();
    expect(screen.getByText("排队第 2 位")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "删除" })).toBeNull();

    await user.click(screen.getAllByRole("button", { name: "取消" })[1]);
    expect(mockedCancelChapterDownload).toHaveBeenCalledWith(
      "100002-chapter-002",
    );
  });

  it("pauses an active download and resumes a paused chapter", async () => {
    mockedGetChapterDownloads.mockResolvedValue([
      {
        ...completedDownloadTask,
        status: "running",
        completedPages: 1,
      },
      {
        ...completedDownloadTask,
        taskId: "100002-chapter-002",
        chapterId: "100002-chapter-002",
        title: "Async transports",
        status: "paused",
        completedPages: 1,
      },
    ]);
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("link", { name: "下载" }));
    expect(await screen.findByText("已暂停")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "暂停" }));
    expect(mockedPauseChapterDownload).toHaveBeenCalledWith(
      "100002-chapter-001",
    );

    await user.click(screen.getByRole("button", { name: "恢复" }));
    expect(mockedResumeChapterDownload).toHaveBeenCalledWith(
      "100002-chapter-002",
      "100002",
    );
    expect(screen.getByRole("button", { name: "删除" })).toBeInTheDocument();
  });

  it("cancels active and retries failed chapter downloads", async () => {
    mockedGetChapterDownloads.mockResolvedValue([
      {
        ...completedDownloadTask,
        status: "running",
        completedPages: 1,
      },
      {
        ...completedDownloadTask,
        taskId: "100002-chapter-002",
        chapterId: "100002-chapter-002",
        title: "Async transports",
        status: "failed",
        completedPages: 1,
      },
    ]);
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("link", { name: "下载" }));
    await user.click(await screen.findByRole("button", { name: "取消" }));
    expect(mockedCancelChapterDownload).toHaveBeenCalledWith(
      "100002-chapter-001",
    );

    await user.click(screen.getByRole("button", { name: "重试" }));
    expect(mockedDownloadChapter).toHaveBeenCalledWith(
      "100002-chapter-002",
      "100002",
    );
  });

  it("isolates the developer PoC in its own route", async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("link", { name: "开发 PoC" }));

    expect(
      await screen.findByRole("heading", { name: "核心链路验证" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "加载 mock 目录" }),
    ).toBeInTheDocument();
  });

  it("collapses and expands the sidebar", async () => {
    const user = userEvent.setup();
    const { container } = render(<App />);

    await user.click(await screen.findByRole("button", { name: "折叠导航" }));
    expect(container.querySelector(".desktop-app")).toHaveClass(
      "nav-collapsed",
    );

    await user.click(await screen.findByRole("button", { name: "展开导航" }));
    expect(container.querySelector(".desktop-app")).not.toHaveClass(
      "nav-collapsed",
    );
  });

  it("uses bottom navigation on mobile platforms", async () => {
    mockedGetRuntimeInfo.mockResolvedValue({
      productName: "jmcomic-tauri",
      version: "0.1.0",
      platform: "android",
      desktop: false,
    });
    const user = userEvent.setup();
    const { container } = render(<App />);

    expect(
      await screen.findByRole("navigation", { name: "移动端主导航" }),
    ).toBeInTheDocument();
    expect(screen.queryByRole("navigation", { name: "主导航" })).toBeNull();
    expect(container.querySelector(".desktop-app")).toBeNull();

    await user.click(screen.getByRole("link", { name: "本地图库" }));
    expect(
      await screen.findByRole("heading", { name: "本地图库" }),
    ).toBeInTheDocument();
  });

  it("hides mobile navigation in immersive reader routes", async () => {
    window.location.hash = "#/reader/100002-chapter-001";
    mockedGetRuntimeInfo.mockResolvedValue({
      productName: "jmcomic-tauri",
      version: "0.1.0",
      platform: "ios",
      desktop: false,
    });
    const { container } = render(<App />);

    expect(
      await screen.findByRole("heading", { name: "Typed commands", level: 1 }),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("navigation", { name: "移动端主导航" }),
    ).toBeNull();
    expect(container.querySelector(".mobile-topbar")).toBeNull();
    expect(
      screen.getByRole("link", { name: "← 返回漫画详情" }),
    ).toBeInTheDocument();
  });

  it("handles runtime errors before choosing a layout", async () => {
    mockedGetRuntimeInfo.mockRejectedValueOnce(new Error("IPC unavailable"));
    const user = userEvent.setup();
    render(<App />);

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "IPC unavailable",
    );
    await user.click(screen.getByRole("button", { name: "重试" }));
    expect(
      await screen.findByRole("heading", { name: "搜索" }),
    ).toBeInTheDocument();
  });

  it("searches the catalog through the core adapter", async () => {
    mockedSearchCatalog.mockResolvedValue({
      items: [
        {
          id: "100002",
          title: "Tauri Field Guide",
          author: "WebView Team",
          coverId: "mock-cover",
          tags: ["tauri"],
        },
      ],
      total: 1,
      query: "tauri",
    });
    const user = userEvent.setup();
    render(<App />);

    await user.type(await screen.findByLabelText("搜索漫画"), "tauri");
    await user.click(screen.getByRole("button", { name: "搜索" }));

    expect(await screen.findByText("Tauri Field Guide")).toBeInTheDocument();
    expect(mockedSearchCatalog).toHaveBeenCalledWith("tauri", 1, "latest");
  });

  it("paginates and changes catalog sorting", async () => {
    mockedSearchCatalog.mockImplementation(async (_query, page = 1) => ({
      items:
        page === 1
          ? [
              {
                id: "100001",
                title: "Rust Core Handbook",
                author: "Ferris",
                coverId: "mock-cover",
                tags: ["rust"],
              },
              {
                id: "100002",
                title: "Tauri Field Guide",
                author: "WebView Team",
                coverId: "mock-cover",
                tags: ["tauri"],
              },
            ]
          : [
              {
                id: "100003",
                title: "Offline Reader",
                author: "Library Team",
                coverId: "mock-cover",
                tags: ["offline"],
              },
            ],
      total: 3,
      query: "tauri",
    }));
    const user = userEvent.setup();
    render(<App />);

    await user.type(await screen.findByLabelText("搜索漫画"), "tauri");
    await user.click(screen.getByRole("button", { name: "搜索" }));
    expect(await screen.findByText("Tauri Field Guide")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "下一页" }));
    expect(await screen.findByText("Offline Reader")).toBeInTheDocument();
    expect(mockedSearchCatalog).toHaveBeenCalledWith("tauri", 2, "latest");
    expect(screen.getByText("第 2 / 2 页")).toBeInTheDocument();

    await user.selectOptions(screen.getByLabelText("排序方式"), "most_viewed");
    expect(mockedSearchCatalog).toHaveBeenCalledWith("tauri", 1, "most_viewed");
  });

  it("shows an initial search prompt instead of an empty result", async () => {
    render(<App />);

    expect(
      await screen.findByRole("heading", { name: "输入关键词开始搜索" }),
    ).toBeInTheDocument();
    expect(screen.queryByText("共 0 项")).toBeNull();
    expect(screen.queryByRole("heading", { name: "没有匹配结果" })).toBeNull();
  });

  it("shows a placeholder instead of sending real covers to the mock protocol", async () => {
    mockedSearchCatalog.mockImplementation(async (query) => ({
      items: query
        ? [
            {
              id: "100002",
              title: "Tauri Field Guide",
              author: "WebView Team",
              coverId: "",
              tags: ["tauri"],
            },
          ]
        : [],
      total: query ? 1 : 0,
      query,
    }));
    const user = userEvent.setup();
    render(<App />);

    await user.type(await screen.findByLabelText("搜索漫画"), "tauri");
    await user.click(screen.getByRole("button", { name: "搜索" }));

    expect(
      await screen.findByRole("img", {
        name: "Tauri Field Guide 封面暂不可用",
      }),
    ).toBeInTheDocument();
    expect(mockedMockImageUrl).not.toHaveBeenCalled();
  });

  it("loads a real cover after the first protocol miss", async () => {
    mockedSearchCatalog.mockImplementation(async (query) => ({
      items: query
        ? [
            {
              id: "100002",
              title: "Tauri Field Guide",
              author: "WebView Team",
              coverId: "jm-cover-100002",
              tags: ["tauri"],
            },
          ]
        : [],
      total: query ? 1 : 0,
      query,
    }));
    const user = userEvent.setup();
    render(<App />);

    await user.type(await screen.findByLabelText("搜索漫画"), "tauri");
    await user.click(screen.getByRole("button", { name: "搜索" }));
    const image = await screen.findByRole("img", {
      name: "Tauri Field Guide 封面",
    });
    fireEvent.error(image);

    await waitFor(() =>
      expect(mockedLoadCatalogCover).toHaveBeenCalledWith("jm-cover-100002"),
    );
    await waitFor(() =>
      expect(image).toHaveAttribute(
        "src",
        "jmimg://localhost/jm-cover-100002?retry=1",
      ),
    );
  });

  it("opens catalog details and returns to search", async () => {
    mockedSearchCatalog.mockResolvedValue({
      items: [
        {
          id: "100002",
          title: "Tauri Field Guide",
          author: "WebView Team",
          coverId: "mock-cover",
          tags: ["tauri"],
        },
      ],
      total: 1,
      query: "",
    });
    const user = userEvent.setup();
    render(<App />);

    await user.click(
      await screen.findByRole("link", {
        name: "查看 Tauri Field Guide 详情",
      }),
    );

    expect(
      await screen.findByRole("heading", {
        name: "Tauri Field Guide",
        level: 1,
      }),
    ).toBeInTheDocument();
    expect(screen.getByText("Mock catalog detail")).toBeInTheDocument();
    expect(screen.getByText("Typed commands")).toBeInTheDocument();
    expect(screen.getByText("共 2 话")).toBeInTheDocument();
    expect(mockedGetCatalogDetail).toHaveBeenCalledWith("100002");

    await user.click(screen.getByRole("link", { name: "← 返回搜索" }));
    expect(
      await screen.findByRole("heading", { name: "搜索" }),
    ).toBeInTheDocument();
  });

  it("shows an empty chapter state", async () => {
    window.location.hash = "#/library/100003";
    mockedGetCatalogDetail.mockResolvedValue({
      ...tauriDetail,
      id: "100003",
      title: "Offline Reader",
      chapters: [],
    });
    render(<App />);

    expect(
      await screen.findByRole("heading", { name: "暂无章节" }),
    ).toBeInTheDocument();
    expect(screen.getByText("共 0 话")).toBeInTheDocument();
    expect(mockedGetCatalogDetail).toHaveBeenCalledWith("100003");
  });

  it("retries a failed catalog detail request", async () => {
    window.location.hash = "#/library/100002";
    mockedGetCatalogDetail.mockRejectedValueOnce(
      new Error("detail unavailable"),
    );
    const user = userEvent.setup();
    render(<App />);

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "detail unavailable",
    );
    await user.click(screen.getByRole("button", { name: "重试" }));

    expect(
      await screen.findByRole("heading", {
        name: "Tauri Field Guide",
        level: 1,
      }),
    ).toBeInTheDocument();
    expect(mockedGetCatalogDetail).toHaveBeenCalledTimes(2);
  });

  it("reads a chapter and navigates between chapters", async () => {
    window.location.hash = "#/library/100002";
    mockedGetReaderChapter.mockImplementation((id) =>
      Promise.resolve(
        id === "100002-chapter-002"
          ? asyncTransportsChapter
          : typedCommandsChapter,
      ),
    );
    const user = userEvent.setup();
    render(<App />);

    await user.click(
      await screen.findByRole("link", { name: "阅读 Typed commands" }),
    );

    expect(
      await screen.findByRole("heading", { name: "Typed commands", level: 1 }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("img", { name: "Typed commands 第 1 页" }),
    ).toBeInTheDocument();
    expect(screen.getByText("第 2 / 2 页")).toBeInTheDocument();

    await user.click(
      screen.getByRole("link", { name: /下一章：Async transports/ }),
    );
    expect(
      await screen.findByRole("heading", {
        name: "Async transports",
        level: 1,
      }),
    ).toBeInTheDocument();

    await user.click(
      screen.getByRole("link", { name: /上一章：Typed commands/ }),
    );
    expect(
      await screen.findByRole("heading", { name: "Typed commands", level: 1 }),
    ).toBeInTheDocument();
    expect(mockedGetReaderChapter).toHaveBeenCalledWith(
      "100002-chapter-002",
      "100002",
    );
  });

  it("loads an uncached online image asynchronously before retrying its URL", async () => {
    window.location.hash = "#/reader/100002-chapter-001";
    render(<App />);

    const image = await screen.findByRole("img", {
      name: "Typed commands 第 1 页",
    });
    fireEvent.error(image);

    await waitFor(() =>
      expect(mockedLoadReaderImage).toHaveBeenCalledWith(
        "reader-100002-chapter-001-page-001",
      ),
    );
    await waitFor(() => expect(image.getAttribute("src")).toContain("retry=1"));
    fireEvent.load(image);
  });

  it("does not call the online image loader for offline image errors", async () => {
    window.location.hash = "#/offline/100002-chapter-001";
    render(<App />);

    fireEvent.error(
      await screen.findByRole("img", { name: "Typed commands 第 1 页" }),
    );

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "第 1 页加载失败",
    );
    expect(mockedLoadReaderImage).not.toHaveBeenCalled();
  });

  it("zooms with controls and keyboard shortcuts within bounded page widths", async () => {
    window.location.hash = "#/reader/100002-chapter-001";
    const user = userEvent.setup();
    render(<App />);

    expect(
      await screen.findByRole("heading", { name: "Typed commands", level: 1 }),
    ).toBeInTheDocument();
    const output = () => document.querySelector(".reader-controls output");
    const pages = () => document.querySelector(".reader-pages");
    expect(output()).toHaveTextContent("适应宽度");
    expect(pages()?.getAttribute("style")).toContain("100%");

    await user.click(screen.getByRole("button", { name: "放大" }));
    expect(output()).toHaveTextContent("125%");
    expect(pages()?.getAttribute("style")).toContain("900px");
    fireEvent.keyDown(window, { key: "-" });
    expect(output()).toHaveTextContent("100%");
    fireEvent.keyDown(window, { key: "=" });
    expect(output()).toHaveTextContent("125%");
    fireEvent.keyDown(window, { key: "0" });
    expect(output()).toHaveTextContent("100%");

    await user.click(screen.getByRole("button", { name: "适应宽度" }));
    await user.click(screen.getByRole("button", { name: "缩小" }));
    expect(output()).toHaveTextContent("75%");
    await user.click(screen.getByRole("button", { name: "缩小" }));
    expect(output()).toHaveTextContent("50%");
    expect(screen.getByRole("button", { name: "缩小" })).toBeDisabled();
    act(() => useReaderZoom.setState({ zoom: 200 }));
    expect(output()).toHaveTextContent("200%");
    expect(screen.getByRole("button", { name: "放大" })).toBeDisabled();
  });

  it("restores the saved zoom preference for offline reading", async () => {
    window.localStorage.setItem(
      READER_ZOOM_STORAGE_KEY,
      JSON.stringify({ state: { zoom: 175 }, version: 0 }),
    );
    await act(async () => {
      await useReaderZoom.persist.rehydrate();
    });
    window.location.hash = "#/offline/100002-chapter-001";
    const user = userEvent.setup();
    render(<App />);

    expect(
      await screen.findByRole("heading", { name: "Typed commands", level: 1 }),
    ).toBeInTheDocument();
    expect(document.querySelector(".reader-controls output")).toHaveTextContent(
      "175%",
    );
    expect(
      document.querySelector(".reader-pages")?.getAttribute("style"),
    ).toContain("1260px");

    await user.click(screen.getByRole("button", { name: "100%" }));
    expect(document.querySelector(".reader-controls output")).toHaveTextContent(
      "100%",
    );
    const saved = JSON.parse(
      window.localStorage.getItem(READER_ZOOM_STORAGE_KEY) ?? "{}",
    );
    expect(saved.state.zoom).toBe(100);
    expect(mockedGetOfflineChapter).toHaveBeenCalledWith("100002-chapter-001");
    expect(mockedGetReaderPrefetchPlan).not.toHaveBeenCalled();
  });

  it("limits online prefetch to two concurrent image requests", async () => {
    window.location.hash = "#/reader/100002-chapter-001";
    const pages = [1, 2, 3, 4].map((page) => ({
      id: `100002-chapter-001-page-00${page}`,
      imageId: `reader-100002-chapter-001-page-00${page}`,
    }));
    mockedGetReaderChapter.mockResolvedValue({
      ...typedCommandsChapter,
      pages,
    });
    mockedGetReaderPrefetchPlan.mockResolvedValue({
      chapterId: "100002-chapter-001",
      generation: 1,
      imageIds: pages.slice(0, 3).map((page) => page.imageId),
    });
    const resolvers = new Map<string, () => void>();
    mockedPrefetchReaderImage.mockImplementation(
      (_chapterId, _generation, imageId) =>
        new Promise<boolean>((resolve) => {
          resolvers.set(imageId, () => resolve(true));
        }),
    );
    render(<App />);

    expect(
      await screen.findByRole("heading", { name: "Typed commands", level: 1 }),
    ).toBeInTheDocument();
    await waitFor(() =>
      expect(mockedPrefetchReaderImage).toHaveBeenCalledTimes(2),
    );
    expect(mockedPrefetchReaderImage).not.toHaveBeenCalledWith(
      "100002-chapter-001",
      1,
      pages[2].imageId,
    );

    await act(async () => {
      resolvers.get(pages[0].imageId)?.();
      await Promise.resolve();
    });
    await waitFor(() =>
      expect(mockedPrefetchReaderImage).toHaveBeenCalledTimes(3),
    );
    expect(mockedPrefetchReaderImage).toHaveBeenLastCalledWith(
      "100002-chapter-001",
      1,
      pages[2].imageId,
    );
    await act(async () => {
      for (const resolve of resolvers.values()) resolve();
      await Promise.resolve();
    });
  });

  it("shows an empty reader state for a chapter without pages", async () => {
    window.location.hash = "#/reader/100001-chapter-003";
    mockedGetReaderChapter.mockResolvedValue({
      ...asyncTransportsChapter,
      id: "100001-chapter-003",
      catalogId: "100001",
      title: "Atomic downloads",
    });
    render(<App />);

    expect(
      await screen.findByRole("heading", { name: "本章节暂无图片" }),
    ).toBeInTheDocument();
    expect(screen.getByText(/共 0 页/)).toBeInTheDocument();
  });

  it("retries a failed reader request", async () => {
    window.location.hash = "#/reader/100002-chapter-001";
    mockedGetReaderChapter.mockRejectedValueOnce(
      new Error("reader unavailable"),
    );
    const user = userEvent.setup();
    render(<App />);

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "reader unavailable",
    );
    await user.click(screen.getByRole("button", { name: "重试" }));

    expect(
      await screen.findByRole("heading", { name: "Typed commands", level: 1 }),
    ).toBeInTheDocument();
    expect(mockedGetReaderChapter).toHaveBeenCalledTimes(2);
  });

  it("searches the offline library and navigates offline chapters", async () => {
    mockedSearchOffline.mockResolvedValue({
      items: [
        {
          chapterId: "100002-chapter-001",
          catalogId: "100002",
          catalogTitle: "Tauri Field Guide",
          author: "WebView Team",
          title: "Typed commands",
          pageCount: 2,
          coverImageId: "offline-100002-chapter-001-page-001",
        },
      ],
      total: 1,
      query: "webview",
    });
    mockedGetOfflineChapter.mockImplementation((id) =>
      Promise.resolve(
        id === "100002-chapter-002"
          ? asyncTransportsChapter
          : typedCommandsChapter,
      ),
    );
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("link", { name: "本地图库" }));
    await user.type(await screen.findByLabelText("搜索本地图库"), "webview");
    await user.click(screen.getByRole("button", { name: "搜索" }));
    expect(mockedSearchOffline).toHaveBeenCalledWith("webview");

    await user.click(
      await screen.findByRole("link", { name: "离线阅读 Typed commands" }),
    );
    expect(
      await screen.findByRole("heading", { name: "Typed commands", level: 1 }),
    ).toBeInTheDocument();
    await user.click(
      screen.getByRole("link", { name: /下一章：Async transports/ }),
    );
    expect(
      await screen.findByRole("heading", {
        name: "Async transports",
        level: 1,
      }),
    ).toBeInTheDocument();
    expect(mockedGetOfflineChapter).toHaveBeenCalledWith("100002-chapter-002");
    expect(mockedGetReaderChapter).not.toHaveBeenCalled();
    expect(mockedGetReaderPrefetchPlan).not.toHaveBeenCalled();
  });

  it("shows an empty offline library", async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("link", { name: "本地图库" }));

    expect(
      await screen.findByRole("heading", { name: "暂无可离线阅读的章节" }),
    ).toBeInTheDocument();
  });

  it("retries a failed offline chapter request", async () => {
    window.location.hash = "#/offline/100002-chapter-001";
    mockedGetOfflineChapter.mockRejectedValueOnce(new Error("offline missing"));
    const user = userEvent.setup();
    render(<App />);

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "offline missing",
    );
    await user.click(screen.getByRole("button", { name: "重试" }));

    expect(
      await screen.findByRole("heading", { name: "Typed commands", level: 1 }),
    ).toBeInTheDocument();
    expect(mockedGetOfflineChapter).toHaveBeenCalledTimes(2);
    expect(mockedGetReaderChapter).not.toHaveBeenCalled();
  });

  it("restores reading progress and saves a newly visible page", async () => {
    window.location.hash = "#/reader/100002-chapter-001";
    mockedGetReadingProgress.mockResolvedValue(readingProgress);
    let trigger: ((entries: IntersectionObserverEntry[]) => void) | undefined;
    vi.stubGlobal(
      "IntersectionObserver",
      class {
        constructor(callback: IntersectionObserverCallback) {
          trigger = (entries) => callback(entries, {} as IntersectionObserver);
        }
        observe() {}
        disconnect() {}
      },
    );
    const scrollIntoView = vi.fn();
    window.HTMLElement.prototype.scrollIntoView = scrollIntoView;
    render(<App />);

    expect(
      await screen.findByRole("heading", { name: "Typed commands", level: 1 }),
    ).toBeInTheDocument();
    const restoredImage = screen.getByRole("img", {
      name: "Typed commands 第 2 页",
    });
    await waitFor(() =>
      expect(restoredImage).toHaveAttribute("loading", "eager"),
    );
    expect(restoredImage).toHaveAttribute("width", "720");
    expect(restoredImage).toHaveAttribute("height", "960");
    Object.defineProperty(restoredImage, "complete", {
      configurable: true,
      value: true,
    });
    fireEvent.load(restoredImage);
    await waitFor(() => expect(scrollIntoView).toHaveBeenCalled());

    const firstPage = document.querySelector('[data-page-index="1"]');
    expect(firstPage).not.toBeNull();
    act(() => {
      trigger?.([
        {
          target: firstPage,
          isIntersecting: true,
        } as IntersectionObserverEntry,
      ]);
    });

    await waitFor(() =>
      expect(mockedSaveReadingProgress).toHaveBeenCalledWith(
        expect.objectContaining({
          chapterId: "100002-chapter-001",
          pageIndex: 1,
          pageCount: 2,
        }),
      ),
    );
  });

  it("continues recent reading offline when files are available", async () => {
    mockedGetRecentReading.mockResolvedValue([readingProgress]);
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("link", { name: "最近阅读" }));
    expect(await screen.findByText("读到第 2 / 2 页")).toBeInTheDocument();
    await user.click(screen.getByRole("link", { name: "离线续读" }));

    expect(
      await screen.findByRole("heading", { name: "Typed commands", level: 1 }),
    ).toBeInTheDocument();
    expect(mockedGetOfflineChapter).toHaveBeenCalledWith("100002-chapter-001");
    expect(mockedGetReaderChapter).not.toHaveBeenCalled();
  });

  it("adds a favorite from catalog details", async () => {
    window.location.hash = "#/library/100002";
    mockedGetFavorite
      .mockResolvedValueOnce(null)
      .mockResolvedValue(favoriteItem);
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("button", { name: "收藏" }));

    expect(
      await screen.findByRole("button", { name: "取消收藏" }),
    ).toBeInTheDocument();
    expect(mockedAddFavorite).toHaveBeenCalledWith({
      catalogId: "100002",
      catalogTitle: "Tauri Field Guide",
      author: "WebView Team",
      coverId: "mock-cover",
    });
  });

  it("searches favorites and opens offline reading", async () => {
    mockedSearchFavorites.mockResolvedValue({
      items: [favoriteItem],
      total: 1,
      query: "webview",
    });
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("link", { name: "收藏" }));
    await user.type(await screen.findByLabelText("搜索收藏"), "webview");
    await user.click(screen.getByRole("button", { name: "搜索" }));
    expect(mockedSearchFavorites).toHaveBeenCalledWith("webview");

    await user.click(screen.getByRole("link", { name: "离线阅读" }));
    expect(
      await screen.findByRole("heading", { name: "Typed commands", level: 1 }),
    ).toBeInTheDocument();
    expect(mockedGetOfflineChapter).toHaveBeenCalledWith("100002-chapter-001");
  });

  it("removes a favorite and shows the empty state", async () => {
    mockedSearchFavorites
      .mockResolvedValueOnce({ items: [favoriteItem], total: 1, query: "" })
      .mockResolvedValue({ items: [], total: 0, query: "" });
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("link", { name: "收藏" }));
    await user.click(await screen.findByRole("button", { name: "取消收藏" }));

    expect(mockedRemoveFavorite).toHaveBeenCalledWith("100002");
    expect(
      await screen.findByRole("heading", { name: "暂无收藏" }),
    ).toBeInTheDocument();
  });

  it("shows catalog errors in the library", async () => {
    mockedSearchCatalog.mockRejectedValue(new Error("upstream failed"));
    render(<App />);

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "upstream failed",
    );
  });

  it("redirects anonymous users to login", async () => {
    mockedGetSession.mockResolvedValue(anonymousSession);

    render(<App />);

    expect(
      await screen.findByRole("heading", { name: "登录 JMComic" }),
    ).toBeInTheDocument();
  });

  it("logs in and returns to the library", async () => {
    mockedGetSession.mockResolvedValue(anonymousSession);
    mockedLogin.mockResolvedValue(authenticatedSession);
    const user = userEvent.setup();
    render(<App />);

    await user.type(await screen.findByLabelText("用户名"), "demo");
    await user.type(screen.getByLabelText("密码"), "correct-password");
    await user.click(await screen.findByRole("button", { name: "登录" }));

    expect(
      await screen.findByRole("heading", { name: "搜索" }),
    ).toBeInTheDocument();
    expect(mockedLogin).toHaveBeenCalledWith({
      username: "demo",
      password: "correct-password",
    });
  });

  it("keeps the user on login when credentials are rejected", async () => {
    mockedGetSession.mockResolvedValue(anonymousSession);
    mockedLogin.mockRejectedValue({ message: "用户名或密码错误" });
    const user = userEvent.setup();
    render(<App />);

    await user.type(await screen.findByLabelText("用户名"), "demo");
    await user.type(screen.getByLabelText("密码"), "wrong-password");
    await user.click(await screen.findByRole("button", { name: "登录" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "用户名或密码错误",
    );
    expect(
      screen.getByRole("heading", { name: "登录 JMComic" }),
    ).toBeInTheDocument();
  });

  it("logs out and returns to login", async () => {
    mockedLogout.mockResolvedValue(anonymousSession);
    const user = userEvent.setup();
    render(<App />);

    await user.click(await screen.findByRole("button", { name: "退出登录" }));

    expect(
      await screen.findByRole("heading", { name: "登录 JMComic" }),
    ).toBeInTheDocument();
    expect(mockedLogout).toHaveBeenCalledOnce();
  });
});
