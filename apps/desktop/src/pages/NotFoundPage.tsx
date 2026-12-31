import { Link } from "react-router-dom";
import { Compass } from "lucide-react";

/** 未知路由 / 对象不存在的 404 占位页（docs/18 §5、§9.1 第 5 条）。 */
export function NotFoundPage() {
  return (
    <section className="flex h-full flex-col items-center justify-center gap-4 p-6">
      <Compass className="h-10 w-10 text-muted-foreground" aria-hidden="true" />
      <h1 className="text-2xl font-semibold text-foreground">页面不存在（404）</h1>
      <p className="max-w-md text-center text-sm text-muted-foreground">
        当前路由或访问的对象不存在，可能已被归档、删除或链接已失效。此处不展示业务数据。
      </p>
      <Link
        to="/"
        className="rounded-md bg-primary px-4 py-2 text-sm text-primary-foreground hover:opacity-90"
      >
        返回工作台
      </Link>
    </section>
  );
}
