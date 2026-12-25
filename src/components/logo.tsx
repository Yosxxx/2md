import icon from "../../app-icon.svg";

/** Always next to the name, so it says nothing to screen readers. */
export function Logo({ className }: { className?: string }) {
  return <img src={icon} alt="" draggable={false} className={className} />;
}
