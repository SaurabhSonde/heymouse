import { Dialog as DialogPrimitive } from "@base-ui/react/dialog";
import { Icon } from "@/components/icon";
import { Dialog, DialogClose, DialogDescription, DialogOverlay, DialogPortal, DialogTitle } from "@/components/ui/dialog";
import { WINDOW_ID } from "@/components/window-frame";
import { cn } from "@/lib/utils";

/**
 * A sheet over the window, as in the app design: it dims the window inside
 * its rounded corners and floats a card in the middle. Built from the shadcn
 * dialog's parts, placed in the window rather than over the whole screen.
 */
export function Sheet({
  open,
  onOpenChange,
  title,
  description,
  footer,
  className,
  initialFocus,
  children,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: React.ReactNode;
  footer?: React.ReactNode;
  className?: string;
  /** What to focus when it opens, like a search field. */
  initialFocus?: React.RefObject<HTMLElement | null>;
  children?: React.ReactNode;
}) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogPortal container={document.getElementById(WINDOW_ID)}>
        <DialogOverlay className="absolute inset-0 bg-[rgb(11_11_12/0.28)] duration-200 supports-backdrop-filter:backdrop-blur-[2px]" />
        <DialogPrimitive.Popup
          initialFocus={initialFocus}
          className={cn(
            "absolute top-1/2 left-1/2 z-50 w-[448px] max-w-[calc(100%-2rem)] -translate-x-1/2 -translate-y-1/2 overflow-hidden rounded-3xl bg-card text-ink shadow-[0_0_0_1px_rgb(var(--line)/0.08),0_30px_80px_-20px_rgb(11_11_12/0.5)] outline-none",
            "duration-300 ease-(--ease-out-expo) data-open:animate-in data-open:fade-in-0 data-open:zoom-in-[0.98] data-open:slide-in-from-bottom-2",
            "data-closed:animate-out data-closed:duration-150 data-closed:fade-out-0 data-closed:zoom-out-[0.98]",
            className,
          )}
        >
          <div className="flex items-start justify-between gap-3 px-5 pt-5 pb-2">
            <div className="min-w-0">
              <DialogTitle className="text-title font-semibold tracking-[-0.01em]">{title}</DialogTitle>
              {description && <DialogDescription className="mt-1 text-small text-sub">{description}</DialogDescription>}
            </div>
            <DialogClose
              aria-label="Close"
              className="-mt-1 -mr-2 flex size-8 flex-none items-center justify-center rounded-lg text-sub transition-colors duration-150 hover:bg-ink/5 hover:text-ink"
            >
              <Icon name="close" />
            </DialogClose>
          </div>
          {children}
          {footer && <div className="border-t border-line/6 px-5 pt-3.5 pb-4 text-small text-sub">{footer}</div>}
        </DialogPrimitive.Popup>
      </DialogPortal>
    </Dialog>
  );
}
