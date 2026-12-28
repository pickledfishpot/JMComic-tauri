import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { getPocSnapshot, onDownloadProgress } from "./platform/poc";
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

describe("desktop application", () => {
  beforeEach(() => {
    window.location.hash = "";
    vi.resetAllMocks();
    mockedGetRuntimeInfo.mockResolvedValue({
      productName: "jmcomic-tauri",
      version: "0.1.0",
      platform: "macos",
      desktop: true,
    });
    mockedGetPocSnapshot.mockResolvedValue({ catalog: [], downloads: [] });
    mockedOnDownloadProgress.mockResolvedValue(vi.fn());
  });

  it("opens the library by default", () => {
    render(<App />);

    expect(
      screen.getByRole("heading", { name: "本地图库" }),
    ).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "开发 PoC" })).toBeInTheDocument();
  });

  it("navigates to settings and loads runtime information", async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.click(screen.getByRole("link", { name: "设置" }));

    expect(await screen.findByText("jmcomic-tauri")).toBeInTheDocument();
    expect(screen.getByText("0.1.0")).toBeInTheDocument();
    expect(screen.getByText("macos")).toBeInTheDocument();
    expect(mockedGetRuntimeInfo).toHaveBeenCalledOnce();
  });

  it("shows persisted downloads in the downloads route", async () => {
    mockedGetPocSnapshot.mockResolvedValue({
      catalog: [],
      downloads: [
        {
          taskId: "task-1",
          assetId: "mock-item",
          status: "completed",
          filePath: "/tmp/mock-item.txt",
        },
      ],
    });
    const user = userEvent.setup();
    render(<App />);

    await user.click(screen.getByRole("link", { name: "下载" }));

    expect(await screen.findByText("task-1")).toBeInTheDocument();
    expect(screen.getByText("已完成")).toBeInTheDocument();
  });

  it("isolates the developer PoC in its own route", async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.click(screen.getByRole("link", { name: "开发 PoC" }));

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

    await user.click(screen.getByRole("button", { name: "折叠导航" }));
    expect(container.querySelector(".desktop-app")).toHaveClass(
      "nav-collapsed",
    );

    await user.click(screen.getByRole("button", { name: "展开导航" }));
    expect(container.querySelector(".desktop-app")).not.toHaveClass(
      "nav-collapsed",
    );
  });

  it("shows runtime command errors in settings", async () => {
    mockedGetRuntimeInfo.mockRejectedValue(new Error("IPC unavailable"));
    const user = userEvent.setup();
    render(<App />);

    await user.click(screen.getByRole("link", { name: "设置" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "IPC unavailable",
    );
  });
});
