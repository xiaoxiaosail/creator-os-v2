import { cn } from "../../lib/cn";

export interface HelpTextProps {
  /** 字段说明文案；为空不渲染。 */
  text?: string;
  /** 是否为校验错误文案（错误态使用 danger 色 + 图标，docs/20 §5）。 */
  error?: boolean;
  className?: string;
}

/** 表单字段帮助 / 错误文案（docs/20 §2 HelpText、§5：错误文案紧邻字段下方）。 */
export function HelpText({ text, error = false, className }: HelpTextProps) {
  if (!text) return null;
  return (
    <p
      className={cn("mt-1 text-xs", error ? "text-danger" : "text-muted-foreground", className)}
      aria-live={error ? "polite" : undefined}
    >
      {text}
    </p>
  );
}
