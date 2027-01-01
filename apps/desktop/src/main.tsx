import React from "react";
import ReactDOM from "react-dom/client";
import { QueryClientProvider } from "@tanstack/react-query";
import { HashRouter } from "react-router-dom";
import App from "./App";
import { createQueryClient } from "./shared/hooks";
import { ToastProvider } from "./shared/ui/toast/ToastProvider";
import { AppErrorBoundary } from "./app/error-boundary";
import { BootstrapGate, BootstrapProvider, RestartRequiredProvider } from "./app/bootstrap";
import "./styles/index.css";

const queryClient = createQueryClient();

const rootElement = document.getElementById("root");
if (!rootElement) {
  throw new Error("Root element #root was not found");
}

ReactDOM.createRoot(rootElement).render(
  <React.StrictMode>
    <QueryClientProvider client={queryClient}>
      <ToastProvider>
        <HashRouter>
          <RestartRequiredProvider>
            <AppErrorBoundary level="root">
              <BootstrapProvider>
                <BootstrapGate>
                  <App />
                </BootstrapGate>
              </BootstrapProvider>
            </AppErrorBoundary>
          </RestartRequiredProvider>
        </HashRouter>
      </ToastProvider>
    </QueryClientProvider>
  </React.StrictMode>,
);
