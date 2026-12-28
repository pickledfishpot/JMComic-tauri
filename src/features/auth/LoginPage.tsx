import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useState, type FormEvent } from "react";
import { useLocation, useNavigate } from "react-router-dom";
import { errorMessage } from "../../platform/errors";
import { login, sessionKeys, type LoginInput } from "../../platform/session";

export function LoginPage() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const location = useLocation();
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");

  const loginMutation = useMutation({
    mutationFn: (input: LoginInput) => login(input),
    onSuccess: (session) => {
      queryClient.setQueryData(sessionKeys.current, session);
      const from = (location.state as { from?: string } | null)?.from;
      navigate(from ?? "/library", { replace: true });
    },
  });

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    loginMutation.mutate({ username, password });
  }

  return (
    <main className="login-page">
      <section className="login-card" aria-labelledby="login-title">
        <p className="eyebrow">Mock session</p>
        <h1 id="login-title">登录 JMComic</h1>
        <p className="login-description">
          当前使用离线账号验证登录与会话恢复链路。
        </p>

        <form onSubmit={handleSubmit} className="login-form">
          <label>
            用户名
            <input
              name="username"
              autoComplete="username"
              value={username}
              onChange={(event) => setUsername(event.currentTarget.value)}
              required
            />
          </label>
          <label>
            密码
            <input
              name="password"
              type="password"
              autoComplete="current-password"
              value={password}
              onChange={(event) => setPassword(event.currentTarget.value)}
              required
            />
          </label>

          {loginMutation.error ? (
            <p role="alert">{errorMessage(loginMutation.error)}</p>
          ) : null}

          <button type="submit" disabled={loginMutation.isPending}>
            {loginMutation.isPending ? "登录中…" : "登录"}
          </button>
        </form>

        <p className="mock-hint">mock 账号：demo / correct-password</p>
      </section>
    </main>
  );
}
