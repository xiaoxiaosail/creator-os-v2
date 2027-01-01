import { Link } from "react-router-dom";
import { ShieldX } from "lucide-react";

/**
 * 无权限访问预留页（docs/18 §1.2、§5）。
 * 首期本地单用户不触发；多用户 / 手机端权限体系落地后，直接访问无权限路由返回本页。
 */
export function ForbiddenPage() {
  return (
    <section className="flex h-full flex-col items-center justify-center gap-4 p-6">
      <ShieldX className="h-10 w-10 text-muted-foreground" aria-hidden="true" />
      <h1 className="text-2xl font-semibold text-foreground">无权限访问（403）</h1>
      <p className="max-w-md text-center text-sm text-muted-foreground">
        当前账号无权访问该内容或操作；首期本地单用户模式下不会进入本页，多用户权限体系落地后按角色返回此状态。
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
