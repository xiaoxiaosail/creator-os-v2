import type { ReactNode } from "react";
import { Card } from "../../../shared/ui";

interface SectionShellProps {
  title: string;
  description?: string;
  /** 右上角操作区（链接 / 按钮）。 */
  action?: ReactNode;
  children: ReactNode;
  className?: string;
}

/**
 * 工作台分区容器（docs/03 §3.2 六区、docs/19 §2 线框）：标题 + 可选操作区 + 内容区。
 * 各分区自行处理加载 / 空 / 错误状态，单卡失败不阻塞其他分区（docs/19 §2）。
 */
export function SectionShell({ title, description, action, children, className }: SectionShellProps) {
  return (
    <Card
      className={className}
      header={
        <div className="flex items-center justify-between gap-3">
          <div>
            <h2 className="text-sm font-semibold text-foreground">{title}</h2>
            {description ? <p className="mt-0.5 text-xs text-muted-foreground">{description}</p> : null}
          </div>
          {action}
        </div>
      }
    >
      {children}
    </Card>
  );
}
