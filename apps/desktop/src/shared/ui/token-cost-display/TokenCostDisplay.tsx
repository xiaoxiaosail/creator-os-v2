import { cn } from "../../lib/cn";
import { isNullValue, NULL_DISPLAY } from "../internal/null";

export interface TokenCostDisplayProps {
  tokens?: number | null | undefined;
  cost?: number | null | undefined;
  /** MCP / 计费不可得时展示“未知”，不填 0、不编造估算（docs/20 §3.1）。 */
  unavailable?: boolean;
  className?: string;
}

/** Token / 成本展示（docs/20 §3.1 TokenCostDisplay）。 */
export function TokenCostDisplay({ tokens, cost, unavailable = false, className }: TokenCostDisplayProps) {
  if (unavailable) {
    return <span className={cn("text-muted-foreground", className)}>未知</span>;
  }
  const tokenText = isNullValue(tokens) ? NULL_DISPLAY : String(tokens);
  const costText = isNullValue(cost) ? NULL_DISPLAY : `¥${cost.toFixed(4)}`;
  return (
    <span className={cn("inline-flex items-center gap-2 text-sm text-foreground", className)}>
      <span>
        <span className="text-xs text-muted-foreground">Tokens </span>
        {tokenText}
      </span>
      <span aria-hidden="true">·</span>
      <span>
        <span className="text-xs text-muted-foreground">成本 </span>
        {costText}
      </span>
    </span>
  );
}
