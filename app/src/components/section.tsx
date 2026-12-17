import { cn } from "@/lib/utils";

/** A settings card: a title row with an optional control on the right, then its content. */
export function Card({
  title,
  aside,
  children,
  className,
}: {
  title: string;
  aside?: React.ReactNode;
  children: React.ReactNode;
  className?: string;
}) {
  return (
    <section aria-label={title} className={cn("rounded-xl bg-card shadow-card", className)}>
      <div className="flex min-h-8 items-center justify-between gap-3 px-5 pt-4 pb-1">
        <h2 className="text-ui font-semibold tracking-[-0.005em]">{title}</h2>
        {aside}
      </div>
      <div className="px-5 pb-2">{children}</div>
    </section>
  );
}

/** One setting in a card: what it is on the left, its control on the right. */
export function Row({
  title,
  detail,
  children,
  first,
}: {
  title: string;
  detail?: string;
  children: React.ReactNode;
  first?: boolean;
}) {
  return (
    <div className={cn("flex min-h-14 items-center justify-between gap-4 py-3", !first && "border-t border-line/6")}>
      <div className="min-w-0">
        <div className="text-label font-medium">{title}</div>
        {detail && <div className="mt-0.5 text-meta text-sub">{detail}</div>}
      </div>
      <div className="flex flex-none items-center">{children}</div>
    </div>
  );
}
