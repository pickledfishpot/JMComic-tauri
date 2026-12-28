import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import {
  getPocSnapshot,
  mockImageUrl,
  onDownloadProgress,
  refreshCatalog,
  startDownload,
  type DownloadProgress,
} from "./platform/poc";
import { getRuntimeInfo } from "./platform/runtime";

vi.mock("./platform/runtime", () => ({
  getRuntimeInfo: vi.fn(),
}));

vi.mock("./platform/poc", () => ({
  cancelDownload: vi.fn(),
  getPocSnapshot: vi.fn(),
  mockImageUrl: vi.fn(),
  onDownloadProgress: vi.fn(),
  refreshCatalog: vi.fn(),
  startDownload: vi.fn(),
}));

const mockedGetRuntimeInfo = vi.mocked(getRuntimeInfo);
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

describe("App", () => {
  beforeEach(() => {
    vi.resetAllMocks();
    mockedGetRuntimeInfo.mockResolvedValue({
      productName: "jmcomic-tauri",
      version: "0.1.0",
      platform: "macos",
      desktop: true,
    });
    mockedGetPocSnapshot.mockResolvedValue({ catalog: [], downloads: [] });
    mockedOnDownloadProgress.mockResolvedValue(vi.fn());
    mockedImageUrl.mockImplementation((id) => `jmimg://localhost/${id}`);
  });

  it("displays runtime information returned by Rust", async () => {
    render(<App />);

    expect(screen.getByText("正在连接 Rust 核心…")).toBeInTheDocument();
    expect(await screen.findByText("jmcomic-tauri")).toBeInTheDocument();
    expect(screen.getByText("0.1.0")).toBeInTheDocument();
    expect(screen.getByText("macos")).toBeInTheDocument();
    expect(screen.getByText("是")).toBeInTheDocument();
    expect(mockedGetRuntimeInfo).toHaveBeenCalledOnce();
  });

  it("reports command failures without exposing a stack trace", async () => {
    mockedGetRuntimeInfo.mockRejectedValue(new Error("IPC unavailable"));

    render(<App />);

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

    render(<App />);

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

    render(<App />);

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

    render(<App />);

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
