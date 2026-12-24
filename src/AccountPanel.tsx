import type { Account, LoginCode } from "./useAccount";
import "./Account.css";
import "./SkinAvatar.css";

type Props = {
  account: Account | null;
  loginCode: LoginCode | null;
  signing: boolean;
  error: string;
  onSignIn: () => void;
  onSignOut: () => void;
};

export default function AccountPanel({ account }: Props) {
  function openAccount() {
    window.dispatchEvent(new CustomEvent("omnia:navigate", { detail: "account" }));
  }

  return (
    <div className="panel">
      <h3>Аккаунт</h3>
      <p className="info-line">{account ? account.name : "Вход не выполнен"}</p>
      <button className="btn-link accent" onClick={openAccount}>
        {account ? "Управлять аккаунтом" : "Войти через Microsoft"}
      </button>
    </div>
  );
}