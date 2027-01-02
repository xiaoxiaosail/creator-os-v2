/**
 * 项目工作台 · 选题阶段（W5-06、docs/03 §4.3、docs/18 §3.1）：
 * 展示项目选题入口。当前后端未暴露「按项目列出选题」「关联 / 移除选题到项目」的 IPC 命令
 * （见 feedback/W5-06.md 缺口申报），本页不把全局选题当作项目关联结果渲染；
 * 浏览、新建与「选题转项目」在选题中心完成。
 */
import { Link } from "react-router-dom";
import { Banner, Button } from "../../../../shared/ui";

export function TopicsStagePage() {
  return (
    <section className="flex h-full flex-col gap-4 p-6">
      <header className="flex flex-col gap-1">
        <h1 className="text-xl font-semibold text-foreground">项目选题</h1>
        <p className="max-w-3xl text-sm text-muted-foreground">
          沉淀选题角度、目标受众与差异化卖点，评估后转入项目。
        </p>
      </header>

      <Banner
        type="warning"
        title="项目选题关联命令待接入"
        description="当前后端未暴露按项目列出选题、关联 / 移除选题到项目的命令；本页不把全局选题当作项目关联结果展示。可在选题中心浏览、新建或把选题转为项目。"
      />

      <div className="flex flex-wrap items-center gap-2">
        <Link to="/topics">
          <Button type="button" variant="secondary">
            选题中心
          </Button>
        </Link>
        <Link to="/topics/new">
          <Button type="button">新建选题</Button>
        </Link>
      </div>
    </section>
  );
}
