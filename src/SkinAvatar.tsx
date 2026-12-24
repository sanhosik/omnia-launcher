import { useEffect, useRef } from "react";
import { User } from "lucide-react";
import "./SkinAvatar.css";

type Props = { skin: string | null; size?: string };

export default function SkinAvatar({ skin, size = "2rem" }: Props) {
  const ref = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = ref.current;
    if (!canvas || !skin) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.imageSmoothingEnabled = false;
    const img = new Image();
    img.onload = () => {
      ctx.clearRect(0, 0, 8, 8);
      ctx.drawImage(img, 8, 8, 8, 8, 0, 0, 8, 8);
      ctx.drawImage(img, 40, 8, 8, 8, 0, 0, 8, 8);
    };
    img.src = skin;
  }, [skin]);

  if (!skin) {
    return (
      <span className="avatar fallback" style={{ width: size, height: size }}>
        <User size={18} />
      </span>
    );
  }

  return (
    <canvas
      ref={ref}
      className="avatar"
      width={8}
      height={8}
      style={{ width: size, height: size }}
    />
  );
}