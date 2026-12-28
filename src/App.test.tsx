import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import { getRuntimeInfo } from "./platform/runtime";

vi.mock("./platform/runtime", () => ({
  getRuntimeInfo: vi.fn(),
}));

const mockedGetRuntimeInfo = vi.mocked(getRuntimeInfo);

describe("App", () => {
  beforeEach(() => {
    mockedGetRuntimeInfo.mockReset();
  });

  it("displays runtime information returned by Rust", async () => {
    mockedGetRuntimeInfo.mockResolvedValue({
      productName: "jmcomic-tauri",
      version: "0.1.0",
      platform: "macos",
      desktop: true,
    });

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
      "无法读取 Tauri 运行时信息：IPC unavailable",
    );
  });
});
