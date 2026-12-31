import { cn } from "../../lib/cn";
import { isNullValue, NULL_DISPLAY } from "../internal/null";

export interface MoneyDisplayProps {
  /** 金额；null / undefined 显示 —。 */
  amount: number | null | undefined;
  /** 货币符号，默认 ¥。 */
  currency?: string;
  /** 最小单位进制（如分→元传 100）；不传则按原值展示。 */
  minorUnit?: number;
  precision?: number;
  className?: string;
}

/** 金额展示（docs/20 §3.1 MoneyDisplay）：未知 / 空显示 —，不填 0。 */
export function MoneyDisplay({ amount, currency = "¥", minorUnit, precision = 2, className }: MoneyDisplayProps) {
  if (isNullValue(amount)) {
    return <span className={cn("text-muted-foreground", className)}>{NULL_DISPLAY}</span>;
  }
  const normalized = minorUnit ? amount / minorUnit : amount;
  return (
    <span className={cn("font-medium text-foreground", className)}>
      {currency}
      {normalized.toFixed(precision)}
    </span>
  );
}
