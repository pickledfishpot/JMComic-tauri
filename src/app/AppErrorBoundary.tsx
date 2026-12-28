import { Component, type ReactNode } from "react";

interface Props {
  children: ReactNode;
}

interface State {
  error?: Error;
}

export class AppErrorBoundary extends Component<Props, State> {
  state: State = {};

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  render() {
    if (this.state.error) {
      return (
        <section className="error-state" role="alert">
          <h1>页面暂时无法显示</h1>
          <p>{this.state.error.message}</p>
          <button
            type="button"
            onClick={() => this.setState({ error: undefined })}
          >
            重试
          </button>
        </section>
      );
    }

    return this.props.children;
  }
}
