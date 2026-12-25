
import { useState } from "react";
import { login, register } from "./account/omniaAuth";
import type { OmniaUser } from "./account/omniaApi";
import "./OmniaAuth.css";

type Props = {
  onLogin: (user: OmniaUser) => void;
};

function OmniaAuthPage({ onLogin }: Props) {
  const [mode, setMode] = useState<"login" | "register">("login");

  const [nickname, setNickname] = useState("");
  const [loginValue, setLoginValue] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");

  const [error, setError] = useState("");
  const [message, setMessage] = useState("");
  const [loading, setLoading] = useState(false);

  async function handleSubmit(e: React.FormEvent<HTMLFormElement>) {
    e.preventDefault();

    setError("");
    setMessage("");
    setLoading(true);

    try {
      if (mode === "register") {
        const result = await register(nickname, email, password);

        setMessage(
          result.message || "Регистрация завершена. Теперь можно войти."
        );

        setMode("login");
      } else {
        const user = await login(loginValue, password);
        onLogin(user);
      }
    } catch (err) {
      console.error("OMNIA AUTH ERROR:", err);

      setError(
        err instanceof Error ? err.message : "Произошла ошибка"
      );
    } finally {
      setLoading(false);
    }
  }

  return (
    <div className="omnia-auth">
      <div className="omnia-auth-card">
        <img
          src="/logo.png"
          alt="Omnia Launcher"
          className="omnia-auth-logo"
        />

        <h1>
          {mode === "login" ? "Вход в Omnia" : "Создание аккаунта"}
        </h1>

        <p>
          {mode === "login"
            ? "Войдите в свой аккаунт Omnia"
            : "Создайте аккаунт для использования лаунчера"}
        </p>

        <form onSubmit={handleSubmit}>
          {mode === "register" && (
            <input
              type="text"
              placeholder="Никнейм"
              value={nickname}
              onChange={(e) => setNickname(e.target.value)}
              minLength={3}
              maxLength={20}
              required
            />
          )}

          <input
            type={mode === "login" ? "text" : "email"}
            placeholder={
              mode === "login"
                ? "Никнейм или электронная почта"
                : "Электронная почта"
            }
            value={mode === "login" ? loginValue : email}
            onChange={(e) =>
              mode === "login"
                ? setLoginValue(e.target.value)
                : setEmail(e.target.value)
            }
            required
          />

          <input
            type="password"
            placeholder="Пароль"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            minLength={mode === "register" ? 6 : undefined}
            required
          />

          {error && <div className="status error">{error}</div>}
          {message && <div className="status">{message}</div>}

          <button type="submit" disabled={loading}>
            {loading
              ? "Подождите..."
              : mode === "login"
                ? "Войти"
                : "Зарегистрироваться"}
          </button>
        </form>

        <button
          type="button"
          className="omnia-auth-switch"
          onClick={() => {
            setMode(mode === "login" ? "register" : "login");
            setError("");
            setMessage("");
          }}
        >
          {mode === "login"
            ? "Нет аккаунта? Зарегистрироваться"
            : "Уже есть аккаунт? Войти"}
        </button>
      </div>
    </div>
  );
}

export default OmniaAuthPage;
