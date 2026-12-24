import { useEffect, useRef } from "react";
import { SkinViewer } from "skinview3d";

export default function SkinPreview({ skin }: { skin: string }) {
  const boxRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const box = boxRef.current;
    if (!box) return;

    const canvas = document.createElement("canvas");
    box.appendChild(canvas);

    const viewer = new SkinViewer({ canvas, width: 720, height: 960 });
    viewer.controls.enableZoom = false;
    viewer.controls.enablePan = false;
    viewer.zoom = 0.9;
    viewer.loadSkin(skin).catch(() => {});

    return () => {
      viewer.dispose();
      canvas.remove();
    };
  }, [skin]);

  return <div ref={boxRef} className="skin-box" />;
}