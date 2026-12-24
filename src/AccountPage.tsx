import { openUrl } from "@tauri-apps/plugin-opener";
import SkinAvatar from "./SkinAvatar";
import { useAccount } from "./useAccount";
import "./Account.css";

export default function AccountPage() {
  const { account, loginCode, signing, error, signIn, signOut } = useAccount();
  const notApproved = error.includes("Invalid app registration");

  return (
    <div className="account-page">
      {account ? (
        <div className="panel account-card">
          <SkinAvatar skin={account.skin} size="6rem" />
          <div className="account-info">
            <div className="account-name">{account.name}</div>
            <div className="build-meta">UUID: {account.uuid}</div>
            <div className="build-meta">Аккаунт Microsoft · Minecraft Java Edition</div>
          </div>
          <button className="btn-small" onClick={signOut}>
            Выйти
          </button>
        </div>
      ) : (
        <div className="panel">
          <h3>Вход через Microsoft</h3>
          <p className="info-line">
            Войди в аккаунт Microsoft, с которым куплен Minecraft Java Edition. Лаунчер покажет
            код, введи его на открывшейся странице Microsoft. Пароль лаунчер не видит.
          </p>
          <button className="btn btn-account" disabled={signing} onClick={signIn}>
            {signing ? "Ожидаю подтверждения..." : "Войти через Microsoft"}
          </button>

          {loginCode && (
            <div className="code-box">
              <span>Введи этот код на странице входа:</span>
              <strong className="code">{loginCode.code}</strong>
              <button className="btn-small" onClick={() => openUrl(loginCode.url)}>
                Открыть страницу
              </button>
            </div>
          )}

          {error && <p className="status error">{error}</p>}

          {notApproved && (
            <p className="status">
              Mojang ещё не подтвердил этот лаунчер. Это нормально: одобрение занимает от недели
              до пары месяцев. Вход заработает сам, как только приложение добавят в список
              разрешённых.
            </p>
          )}
        </div>
      )}

      <div className="panel">
        <h3>О входе</h3>
        <p className="info-line">
          Данные входа хранятся только на этом компьютере, в папке данных лаунчера. Выход из
          аккаунта удаляет их.
        </p>
      </div>
    </div>
  );
}