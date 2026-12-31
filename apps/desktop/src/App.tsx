import { useEffect, useState } from "react";
import { Activity } from "lucide-react";
import { commands } from "./ipc/bindings";

// 脚手架临时示例，后续 W4 页面任务替换/移除。
export default function App() {
  const [pingResult, setPingResult] = useState<string>("…");
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;

    commands
      .appPing()
      .then((value) => {
        if (!cancelled) {
          setPingResult(value);
        }
      })
      .catch((error: unknown) => {
        if (!cancelled) {
          setErrorMessage(error instanceof Error ? error.message : String(error));
        }
      });

    return () => {
      cancelled = true;
    };
  }, []);

  return (
    <main className="min-h-screen bg-background p-8 text-foreground">
      <div className="flex items-center gap-2">
        <Activity className="h-5 w-5 text-primary" aria-hidden="true" />
        <h1 className="text-2xl font-semibold">Creator OS</h1>
      </div>
      <p className="mt-4 text-sm text-muted-foreground">
        脚手架临时示例，后续 W4 页面任务替换/移除
      </p>
      <p className="mt-2 text-sm" data-testid="app-ping-result">
        app_ping: {errorMessage ?? pingResult}
      </p>
    </main>
  );
}
