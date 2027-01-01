import { Banner, EmptyState } from "../../shared/ui";

/**
 * 服务商与模型页签（docs/18 §4.2、docs/02 AI-001–AI-005）：
 * P1 范围占位。服务商目录、模型路由、凭据与默认模型配置由后续服务商 / 凭据卡接入；
 * 本页签不渲染假服务商、假模型或假路由记录。
 */
export function ProvidersPanel() {
  return (
    <div className="flex flex-col gap-4">
      <Banner
        type="info"
        title="服务商与模型配置为 P1 范围"
        description="AI 服务商目录、模型路由、凭据与默认模型选择将在后续服务商 / 凭据卡接入后开放，当前为只读占位。"
      />
      <EmptyState
        title="暂无可展示的服务商与模型"
        description="待服务商目录、模型清单与凭据管理命令落地后，在此展示已接入服务商、可用模型与默认路由；本视图不预填示例数据。"
      />
    </div>
  );
}
