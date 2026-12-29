import { act, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { onChapterDownloadProgress } from "../../platform/downloads";
import {
  getPocSnapshot,
  mockImageUrl,
  onDownloadProgress,
  refreshCatalog,
  startDownload,
  type DownloadProgress,
} from "../../platform/poc";
import { renderWithProviders } from "../../test/renderWithProviders";
import { PocPage } from "./PocPage";

vi.mock("../../platform/downloads", () => ({
  onChapterDownloadProgress: vi.fn(),
  chapterDownloadKeys: { snapshot: ["chapter-downloads", "snapshot"] },
}));

vi.mock("../../platform/poc", () => ({
  cancelDownload: vi.fn(),
  getPocSnapshot: vi.fn(),
  mockImageUrl: vi.fn(),
  onDownloadProgress: vi.fn(),
  refreshCatalog: vi.fn(),
  startDownload: vi.fn(),
}));

const mockedOnChapterDownloadProgress = vi.mocked(onChapterDownloadProgress);
const mockedGetPocSnapshot = vi.mocked(getPocSnapshot);
const mockedOnDownloadProgress = vi.mocked(onDownloadProgress);
const mockedRefreshCatalog = vi.mocked(refreshCatalog);
const mockedStartDownload = vi.mocked(startDownload);
const mockedImageUrl = vi.mocked(mockImageUrl);

const catalogItem = {
  id: "mock-item",
  title: "Tauri Desktop PoC",
  coverId: "mock-cover",
};

describe("PocPage", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    mockedGetPocSnapshot.mockResolvedValue({ catalog: [], downloads: [] });
    mockedOnDownloadProgress.mockResolvedValue(vi.fn());
    mockedOnChapterDownloadProgress.mockResolvedValue(vi.fn());
    mockedImageUrl.mockImplementation((id) => `jmimg://localhost/${id}`);
  });

  it("reports snapshot failures without a stack trace", async () => {
    mockedGetPocSnapshot.mockRejectedValue(new Error("IPC unavailable"));

    renderWithProviders(<PocPage />);

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "IPC unavailable",
    );
  });

  it("loads the mock catalog and renders the protocol image", async () => {
    mockedGetPocSnapshot.mockResolvedValue({
      catalog: [catalogItem],
      downloads: [],
    });
    mockedRefreshCatalog.mockResolvedValue(catalogItem);
    const user = userEvent.setup();

    renderWithProviders(<PocPage />);

    expect(await screen.findByText("Tauri Desktop PoC")).toBeInTheDocument();
    expect(screen.getByRole("img", { name: "Mock cover" })).toHaveAttribute(
      "src",
      "jmimg://localhost/mock-cover",
    );

    await user.click(screen.getByRole("button", { name: "加载 mock 目录" }));
    expect(mockedRefreshCatalog).toHaveBeenCalledOnce();
    await waitFor(() => expect(mockedGetPocSnapshot).toHaveBeenCalledTimes(2));
  });

  it("renders typed download progress events", async () => {
    mockedGetPocSnapshot.mockResolvedValue({
      catalog: [catalogItem],
      downloads: [],
    });
    mockedStartDownload.mockResolvedValue("task-1");
    let listener: ((progress: DownloadProgress) => void) | undefined;
    mockedOnDownloadProgress.mockImplementation((handler) => {
      listener = handler;
      return Promise.resolve(vi.fn());
    });
    const user = userEvent.setup();

    renderWithProviders(<PocPage />);

    await user.click(await screen.findByRole("button", { name: "开始下载" }));
    await waitFor(() =>
      expect(mockedStartDownload).toHaveBeenCalledWith("mock-item", {
        delayMs: 250,
        failDownload: false,
      }),
    );

    act(() => {
      listener?.({
        taskId: "task-1",
        assetId: "mock-item",
        status: "running",
        downloadedBytes: 50,
        totalBytes: 100,
      });
    });
    expect(screen.getByText("50%")).toBeInTheDocument();
    expect(screen.getByText("下载中")).toBeInTheDocument();

    act(() => {
      listener?.({
        taskId: "task-1",
        assetId: "mock-item",
        status: "completed",
        downloadedBytes: 100,
        totalBytes: 100,
      });
    });
    expect(screen.getByText("100%")).toBeInTheDocument();
    expect(screen.getByText("已完成")).toBeInTheDocument();
  });

  it("passes delay and failure injection options to Rust", async () => {
    mockedGetPocSnapshot.mockResolvedValue({
      catalog: [catalogItem],
      downloads: [],
    });
    mockedStartDownload.mockResolvedValue("task-options");
    const user = userEvent.setup();

    renderWithProviders(<PocPage />);

    await user.selectOptions(await screen.findByLabelText("分片延迟"), "1000");
    await user.click(screen.getByLabelText("注入下载失败"));
    await user.click(screen.getByRole("button", { name: "开始下载" }));

    await waitFor(() =>
      expect(mockedStartDownload).toHaveBeenCalledWith("mock-item", {
        delayMs: 1000,
        failDownload: true,
      }),
    );
  });
});
