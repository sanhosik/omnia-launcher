import "./BuildIcon.css";

export default function BuildIcon({ icon, size = "3rem" }: { icon: string; size?: string }) {
  if (icon.startsWith("data:")) {
    return <img className="build-icon" style={{ width: size, height: size }} src={icon} alt="" />;
  }
  return (
    <div className="build-icon default-icon" style={{ width: size, height: size }}>
      <img src="/logo-icon.png" alt="" />
    </div>
  );
}