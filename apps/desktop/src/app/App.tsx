import { useMemo } from "react";
import { RouterProvider } from "react-router-dom";
import { createAppRouter } from "./router";

/** 应用组合根：数据路由 Provider（路由表集中在 app/router.tsx，Provider 在本组件内挂载）。 */
export default function App() {
  const router = useMemo(() => createAppRouter(), []);
  return <RouterProvider router={router} />;
}
