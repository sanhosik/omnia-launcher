import { useEffect, useRef, useState } from "react";
import { Pencil } from "lucide-react";
import Dropdown from "./Dropdown";
import VersionPicker from "./VersionPicker";
import BuildIcon from "./BuildIcon";
import { LOADERS } from "./loaders";
import type { VersionInfo } from "./useVersions";
import "./Modal.css";
import "./Create.css";

type Props = {
  versions: VersionInfo[];
  defaultVersion: string;
  onCreate: (name: string, version: string, loader: string, icon: string) => Promise<void>;
  onClose: () => void;
};

function fileToIcon(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(new Error("Не удалось прочитать файл"));
    reader.onload = () => {
      const img = new Image();
      img.onerror = () => reject(new Error("Это не изображение"));
      img.onload = () => {
        const canvas = document.createElement("canvas");
        canvas.width = 128;
        canvas.height = 128;
        const ctx = canvas.getContext("2d");
        if (!ctx) {
          reject(new Error("Не удалось обработать картинку"));
          return;
        }
        const side = Math.min(img.width, img.height);
        ctx.drawImage(
          img,
          (img.width - side) / 2,
          (img.height - side) / 2,
          side,
          side,
          0,
          0,
          128,
          128
        );
        resolve(canvas.toDataURL("image/png"));
      };
      img.src = String(reader.result);
    };
    reader.readAsDataURL(file);
  });
}

export default function CreateBuildModal({ versions, defaultVersion, onCreate, onClose }: Props) {
  const [name, setName] = useState("");
  const [loader, setLoader] = useState("vanilla");
  const [version, setVersion] = useState(defaultVersion);
  const [snapshots, setSnapshots] = useState(false);
  const [icon, setIcon] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const fileRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  async function pickFile(file: File | undefined) {
    if (!file) return;
    try {
      setIcon(await fileToIcon(file));
      setError("");
    } catch (e) {
      setError(String(e));
    }
  }

  async function submit() {
    setBusy(true);
    setError("");
    try {
      await onCreate(name, version, loader, icon);
      onClose();
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  }

  return (
    <div
      className="modal-backdrop"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="modal">
        <label className="cap-label first">Название</label>
        <input
          className="text-input"
          value={name}
          maxLength={32}
          placeholder="Моя сборка"
          onChange={(e) => setName(e.target.value)}
        />

        <label className="cap-label">Загрузчик модов</label>
        <Dropdown
          value={loader}
          options={LOADERS.map((l) => ({
            value: l.id,
            label: l.label,
            disabled: !l.ready,
            hint: l.ready ? undefined : "скоро",
          }))}
          onChange={setLoader}
        />

        <div className="label-row">
          <label className="cap-label">Версия Minecraft</label>
          <div className="toggle-inline">
            <span className="cap-label">Показывать снапшоты</span>
            <button
              type="button"
              className={"switch" + (snapshots ? " on" : "")}
              role="switch"
              aria-checked={snapshots}
              onClick={() => setSnapshots(!snapshots)}
            >
              <span className="knob" />
            </button>
          </div>
        </div>
        <VersionPicker
          versions={versions}
          value={version}
          snapshots={snapshots}
          onChange={setVersion}
        />

        <label className="cap-label">Иконка</label>
        <div className="icon-row">
          <div className="icon-tile">
            <BuildIcon icon={icon} size="5rem" />
            <button
              type="button"
              className="pencil"
              aria-label="Выбрать картинку"
              onClick={() => fileRef.current?.click()}
            >
              <Pencil size={14} />
            </button>
          </div>
          <input
            ref={fileRef}
            type="file"
            accept="image/*"
            hidden
            onChange={(e) => {
              pickFile(e.target.files?.[0]);
              e.target.value = "";
            }}
          />
          {icon && (
            <button type="button" className="builder-btn" onClick={() => setIcon("")}>
              Сбросить
            </button>
          )}
        </div>

        {error && <p className="status error">{error}</p>}

        <div className="modal-actions">
          <button className="btn-small" onClick={onClose}>
            Отмена
          </button>
          <button className="btn" disabled={busy || !name.trim() || !version} onClick={submit}>
            Создать
          </button>
        </div>
      </div>
    </div>
  );
}