import { AppRoutes } from "./router";

/** 应用组合根：AppShell 布局 + 集中式路由表（路由 Provider 在 main.tsx 注入）。 */
export default function App() {
  return <AppRoutes />;
}
