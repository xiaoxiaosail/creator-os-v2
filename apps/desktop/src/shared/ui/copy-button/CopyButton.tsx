import { useEffect, useState } from "react";
import { Check, Copy } from "lucide-react";
import { IconButton } from "../icon-button/IconButton";

export interface CopyButtonProps {
  /** 待复制文本（任务编号、ID 等；不复制敏感值，docs/20 §2 CopyButton）。 */
  text: string;
  successMessage?: string;
  ariaLabel?: string;
}

async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    const textarea = document.createElement("textarea");
    textarea.value = text;
    textarea.style.position = "fixed";
    textarea.style.opacity = "0";
    document.body.appendChild(textarea);
    textarea.select();
    const copied = document.execCommand("copy");
    document.body.removeChild(textarea);
    return copied;
  }
}

/** 复制按钮（docs/20 §2 CopyButton）：复制成功短暂展示勾选态。 */
export function CopyButton({ text, successMessage = "已复制", ariaLabel = "复制" }: CopyButtonProps) {
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), 2000);
    return () => clearTimeout(timer);
  }, [copied]);

  return (
    <IconButton
      variant="default"
      aria-label={copied ? successMessage : ariaLabel}
      tooltip={copied ? successMessage : ariaLabel}
      onClick={async () => {
        const ok = await copyText(text);
        if (ok) setCopied(true);
      }}
    >
      {copied ? <Check className="h-4 w-4 text-success" aria-hidden="true" /> : <Copy className="h-4 w-4" aria-hidden="true" />}
    </IconButton>
  );
}
