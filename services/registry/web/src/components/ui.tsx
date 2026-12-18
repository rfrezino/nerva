import { cva, type VariantProps } from "class-variance-authority";
import { clsx, type ClassValue } from "clsx";
import type { ButtonHTMLAttributes, HTMLAttributes, InputHTMLAttributes, SelectHTMLAttributes, TextareaHTMLAttributes } from "react";
import { FileSignature, LayoutTemplate, Package } from "lucide-react";
import { twMerge } from "tailwind-merge";

export const cn = (...v: ClassValue[]) => twMerge(clsx(v));

const button = cva(
  "inline-flex items-center justify-center gap-2 rounded-md text-sm font-medium transition-colors disabled:opacity-50 cursor-pointer h-9 px-4",
  {
    variants: {
      variant: {
        primary: "bg-primary text-primary-foreground hover:opacity-90",
        outline: "border border-border bg-card hover:bg-muted",
        ghost: "hover:bg-muted",
        destructive: "border border-border text-destructive hover:bg-muted",
      },
      size: { default: "", sm: "h-8 px-3 text-xs" },
    },
    defaultVariants: { variant: "primary", size: "default" },
  },
);
export function Button({ className, variant, size, ...p }: ButtonHTMLAttributes<HTMLButtonElement> & VariantProps<typeof button>) {
  return <button className={cn(button({ variant, size }), className)} {...p} />;
}

const control = "w-full rounded-md border border-border bg-card px-3 py-2 text-sm placeholder:text-muted-foreground";
export const Input = ({ className, ...p }: InputHTMLAttributes<HTMLInputElement>) => <input className={cn(control, "h-9", className)} {...p} />;
export const Select = ({ className, ...p }: SelectHTMLAttributes<HTMLSelectElement>) => <select className={cn(control, "h-9", className)} {...p} />;
export const Textarea = ({ className, ...p }: TextareaHTMLAttributes<HTMLTextAreaElement>) => <textarea className={cn(control, "min-h-20", className)} {...p} />;

export const Card = ({ className, ...p }: HTMLAttributes<HTMLDivElement>) => (
  <div className={cn("rounded-xl border border-border bg-card p-5 shadow-sm", className)} {...p} />
);

export function Badge({ className, tone = "muted", ...p }: HTMLAttributes<HTMLSpanElement> & { tone?: "muted" | "primary" | "warning" }) {
  const t = { muted: "bg-muted text-muted-foreground", primary: "bg-primary/10 text-primary", warning: "bg-warning/10 text-warning" }[tone];
  return <span className={cn("inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium", t, className)} {...p} />;
}

// One colour and icon per kind of item, so a list reads at a glance.
const KINDS = {
  package: { Icon: Package, badge: "bg-amber-100 text-amber-800", tile: "bg-amber-100 text-amber-700", edge: "border-l-amber-400" },
  contract: { Icon: FileSignature, badge: "bg-sky-100 text-sky-800", tile: "bg-sky-100 text-sky-700", edge: "border-l-sky-400" },
  blueprint: { Icon: LayoutTemplate, badge: "bg-violet-100 text-violet-800", tile: "bg-violet-100 text-violet-700", edge: "border-l-violet-400" },
} as const;
export const kindEdge = (kind: keyof typeof KINDS) => cn("border-l-4", KINDS[kind].edge);
export function KindBadge({ kind }: { kind: keyof typeof KINDS }) {
  const { Icon, badge } = KINDS[kind];
  return <span className={cn("inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-xs font-medium", badge)}><Icon className="size-3.5" aria-hidden />{kind}</span>;
}
export function KindIcon({ kind }: { kind: keyof typeof KINDS }) {
  const { Icon, tile } = KINDS[kind];
  return <span className={cn("inline-flex size-9 shrink-0 items-center justify-center rounded-lg", tile)}><Icon className="size-5" aria-hidden /></span>;
}
