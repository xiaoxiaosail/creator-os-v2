import { Check } from "lucide-react";
import { cn } from "../../lib/cn";

export type StepStatus = "done" | "active" | "error" | "upcoming";

export interface Step {
  title: string;
  description?: string;
  status?: StepStatus;
}

const circleClasses: Record<StepStatus, string> = {
  done: "bg-primary text-primary-foreground",
  active: "border-primary text-primary",
  error: "border-danger text-danger",
  upcoming: "border-border text-muted-foreground",
};

/** 步骤向导（docs/20 §2 Stepper / Wizard）：新建项目、导入预检使用。 */
export function Stepper({ steps, className }: { steps: Step[]; className?: string }) {
  return (
    <ol className={cn("flex items-start", className)}>
      {steps.map((step, index) => {
        const status = step.status ?? "upcoming";
        return (
          <li key={step.title} className="flex flex-1 items-start last:flex-none">
            <div className="flex flex-col items-center gap-1.5">
              <span
                aria-hidden="true"
                className={cn(
                  "flex h-7 w-7 items-center justify-center rounded-full border text-xs font-medium",
                  circleClasses[status],
                )}
              >
                {status === "done" ? <Check className="h-4 w-4" /> : index + 1}
              </span>
              <div className="max-w-[120px] text-center">
                <p className={cn("text-xs font-medium", status === "upcoming" ? "text-muted-foreground" : "text-foreground")}>
                  {step.title}
                </p>
                {step.description ? <p className="text-xs text-muted-foreground">{step.description}</p> : null}
              </div>
            </div>
            {index < steps.length - 1 ? (
              <span aria-hidden="true" className="mx-2 mt-3.5 h-px flex-1 bg-border" />
            ) : null}
          </li>
        );
      })}
    </ol>
  );
}
