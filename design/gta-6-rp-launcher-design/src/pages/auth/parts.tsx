import { useState, type ReactNode } from "react";
import { Eye, EyeOff, KeyRound } from "lucide-react";
import { Button, CapsLabel, TextField } from "../../components/ui";
import { cn } from "../../utils/cn";

/* Shared bits for the auth views. */

export function Title({ children, text }: { children: ReactNode; text?: ReactNode }) {
  return (
    <>
      <h1 className="font-display text-h1 font-semibold text-balance">{children}</h1>
      {text && <p className="mt-3 text-body text-mute">{text}</p>}
    </>
  );
}

export function Submit({ children, disabled, onClick, type = "submit" }: { children: ReactNode; disabled?: boolean; onClick?: () => void; type?: "submit" | "button" }) {
  return (
    <Button type={type} variant="primary" size="xl" shape="d" className="w-full" disabled={disabled} onClick={onClick}>
      <CapsLabel>{children}</CapsLabel>
    </Button>
  );
}

export function Divider({ children }: { children: ReactNode }) {
  return (
    <div className="my-6 flex items-center gap-4 text-small text-mute">
      <span className="h-px flex-1 bg-line" />
      {children}
      <span className="h-px flex-1 bg-line" />
    </div>
  );
}

type Strength = { score: number; label: string; color: string };
function strength(v: string): Strength {
  const score = Math.min(4, Math.floor(v.length / 4) + (/\d/.test(v) ? 1 : 0) - (v.length < 8 ? 1 : 0));
  if (score >= 4) return { score, label: "Надёжный", color: "bg-ok" };
  if (score >= 2) return { score, label: "Средний", color: "bg-warn" };
  return { score: Math.max(1, score), label: "Слабый", color: "bg-bad" };
}

export function PasswordField({ label, withStrength, error, disabled, initial = "" }: { label: string; withStrength?: boolean; error?: ReactNode; disabled?: boolean; initial?: string }) {
  const [show, setShow] = useState(false);
  const [value, setValue] = useState(initial);
  const s = strength(value);
  return (
    <div>
      <TextField
        label={label}
        type={show ? "text" : "password"}
        icon={<KeyRound size={18} />}
        value={value}
        disabled={disabled}
        error={error}
        onChange={(e) => setValue(e.target.value)}
        placeholder="Не короче 8 символов"
        autoComplete={withStrength ? "new-password" : "current-password"}
        right={
          <button type="button" aria-label={show ? "Скрыть пароль" : "Показать пароль"} onClick={() => setShow((v) => !v)} className="-mr-2 flex h-8 w-8 items-center justify-center rounded-thumb text-mute hover:bg-white/[.06] hover:text-fg">
            {show ? <EyeOff size={18} /> : <Eye size={18} />}
          </button>
        }
      />
      {withStrength && value && (
        <div className="mt-2.5 flex items-center gap-3">
          <div className="flex flex-1 gap-1">
            {[0, 1, 2, 3].map((i) => (
              <span key={i} className={cn("h-1 flex-1 rounded-full", i < s.score ? s.color : "bg-night-700")} />
            ))}
          </div>
          <span className="text-small text-mute">{s.label}</span>
        </div>
      )}
    </div>
  );
}
