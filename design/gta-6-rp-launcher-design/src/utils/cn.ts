import { clsx, type ClassValue } from "clsx";
import { extendTailwindMerge } from "tailwind-merge";

/* Teach tailwind-merge the custom type and radius tokens from index.css, otherwise
   `text-small` would be treated as a colour and dropped next to `text-fg`. */
const twMerge = extendTailwindMerge({
  extend: {
    theme: {
      text: ["hero", "num", "display", "h1", "title", "h2", "h3", "lead", "ui", "body", "small", "cap"],
      radius: ["chip", "inner", "thumb", "ctl", "ctl-lg", "card", "media", "modal"],
    },
  },
});

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}
