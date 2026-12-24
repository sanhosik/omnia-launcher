import "./Modal.css";

type Props = {
  major: number;
  busy: boolean;
  progress: { done: number; total: number } | null;
  error: string;
  onYes: () => void;
  onNo: () => void;
};

export default function JavaPrompt({ major, busy, progress, error, onYes, onNo }: Props) {
  return (
    <div className="modal-backdrop">
      <div className="modal">
        <h2>Нужна Java {major}</h2>
        <p className="info-line">
          Для этой версии Minecraft нужна Java {major}, но подходящей на компьютере нет.
          Установить её через лаунчер? Java скачается с серверов Mojang и будет использоваться
          только в Omnia.
        </p>

        {busy && (
          <>
            <div className="bar">
              <div
                style={{
                  width: progress ? `${(progress.done / progress.total) * 100}%` : "0%",
                }}
              />
            </div>
            <p className="status">
              {progress
                ? `Скачано файлов: ${progress.done} из ${progress.total}`
                : "Подготовка..."}
            </p>
          </>
        )}

        {error && <p className="status error">{error}</p>}

        <div className="modal-actions">
          <button className="btn-small" disabled={busy} onClick={onNo}>
            Нет
          </button>
          <button className="btn" disabled={busy} onClick={onYes}>
            Да, установить
          </button>
        </div>
      </div>
    </div>
  );
}