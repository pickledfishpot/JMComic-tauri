import { useEffect, useState } from "react";
import "./App.css";
import { getRuntimeInfo, type RuntimeInfo } from "./platform/runtime";

function App() {
  const [info, setInfo] = useState<RuntimeInfo>();
  const [error, setError] = useState<string>();

  useEffect(() => {
    let active = true;

    getRuntimeInfo()
      .then((value) => {
        if (active) setInfo(value);
      })
      .catch((reason: unknown) => {
        if (active)
          setError(reason instanceof Error ? reason.message : String(reason));
      });

    return () => {
      active = false;
    };
  }, []);

  return (
    <main className="app-shell">
      <section className="status-card" aria-labelledby="app-title">
        <p className="eyebrow">Framework baseline</p>
        <h1 id="app-title">JMComic Tauri</h1>
        <p className="platforms">Windows · macOS · Android · iOS</p>

        {error ? (
          <p role="alert" className="error-message">
            无法读取 Tauri 运行时信息：{error}
          </p>
        ) : info ? (
          <dl className="runtime-details">
            <div>
              <dt>应用</dt>
              <dd>{info.productName}</dd>
            </div>
            <div>
              <dt>版本</dt>
              <dd>{info.version}</dd>
            </div>
            <div>
              <dt>平台</dt>
              <dd>{info.platform}</dd>
            </div>
            <div>
              <dt>桌面模式</dt>
              <dd>{info.desktop ? "是" : "否"}</dd>
            </div>
          </dl>
        ) : (
          <p className="loading">正在连接 Rust 核心…</p>
        )}
      </section>
    </main>
  );
}

export default App;
