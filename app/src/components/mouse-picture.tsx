import { cn } from "@/lib/utils";
import placeholder from "@/assets/mouse-placeholder.svg";

/**
 * The connected mouse. For now an original drawing; this is the one place
 * to swap in a real picture of the connected model.
 */
export function MousePicture({ className }: { className?: string }) {
  return (
    <img
      src={placeholder}
      alt=""
      draggable={false}
      className={cn("pointer-events-none select-none object-contain dark:brightness-90", className)}
    />
  );
}
