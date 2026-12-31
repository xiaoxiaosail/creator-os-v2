import { useState, type ReactNode } from "react";
import {
  BookOpen,
  Bot,
  Briefcase,
  FolderKanban,
  Images,
  Plus,
  Settings,
  Trash2,
} from "lucide-react";
import {
  Avatar,
  Badge,
  Banner,
  Button,
  Checkbox,
  Combobox,
  CommandPalette,
  Dialog,
  DiffViewer,
  Drawer,
  DropdownMenu,
  EmptyState,
  ErrorState,
  HelpText,
  IconButton,
  Input,
  Kbd,
  MoneyDisplay,
  MetricValue,
  Pagination,
  Progress,
  Radio,
  ResizableSplit,
  ScoreDisplay,
  SegmentedControl,
  Select,
  Skeleton,
  StatusBadge,
  Stepper,
  Switch,
  Table,
  Tabs,
  Textarea,
  Timeline,
  TimeText,
  TokenCostDisplay,
  VersionSwitcher,
  ToastProvider,
  useToast,
  type TableColumn,
} from "../index";

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-3">
      <h2 className="text-base font-semibold text-foreground">{title}</h2>
      <div className="flex flex-wrap items-start gap-3 rounded-lg border border-border bg-surface p-4">{children}</div>
    </section>
  );
}

interface ProjectRow {
  id: string;
  name: string;
  status: string;
  updatedAt: string;
}

const sampleProjects: ProjectRow[] = [
  { id: "p1", name: "洱海小院外立面", status: "project_active", updatedAt: "2027-01-01T10:00:00" },
  { id: "p2", name: "民宿改造方案", status: "project_draft", updatedAt: "2026-12-30T18:20:00" },
  { id: "p3", name: "露台栏杆设计", status: "project_archived", updatedAt: "2026-12-20T09:10:00" },
];

const sampleColumns: Array<TableColumn<ProjectRow>> = [
  { key: "name", title: "项目名称" },
  {
    key: "status",
    title: "状态",
    render: (row) => <StatusBadge status={row.status} />,
  },
  {
    key: "updatedAt",
    title: "更新时间",
    render: (row) => <TimeText date={row.updatedAt} />,
  },
];

function ShowcaseBody() {
  const toast = useToast();
  const [dialogOpen, setDialogOpen] = useState(false);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [tab, setTab] = useState("outline");
  const [segment, setSegment] = useState("list");
  const [selectValue, setSelectValue] = useState<string | null>("outline");
  const [comboValue, setComboValue] = useState<string[]>([]);
  const [version, setVersion] = useState<string | null>("v2");
  const [page, setPage] = useState(1);
  const [switchOn, setSwitchOn] = useState(true);
  const [checkbox, setCheckbox] = useState(true);

  return (
    <div className="flex flex-col gap-6 p-6">
      <header className="flex flex-col gap-1">
        <h1 className="text-xl font-semibold text-foreground">基础组件展示（开发态）</h1>
        <p className="text-sm text-muted-foreground">
          本页仅在开发环境构建中可访问；生产构建由路由层按 <Kbd keys="import.meta.env.DEV" /> 守卫。
        </p>
      </header>

      <Section title="Button / IconButton / 操作">
        <Button variant="primary">主要按钮</Button>
        <Button variant="secondary">次要按钮</Button>
        <Button variant="ghost">幽灵按钮</Button>
        <Button variant="danger">危险操作</Button>
        <Button variant="primary" loading>
          提交中
        </Button>
        <Button variant="secondary" disabled>
          禁用态
        </Button>
        <IconButton aria-label="新建" tooltip="新建" onClick={() => toast.info("新建（演示）")}>
          <Plus className="h-4 w-4" />
        </IconButton>
        <IconButton aria-label="删除" tooltip="删除" variant="danger" onClick={() => toast.warning("删除（演示）")}>
          <Trash2 className="h-4 w-4" />
        </IconButton>
        <Kbd keys={["Ctrl", "K"]} />
      </Section>

      <Section title="表单控件">
        <Input placeholder="单行输入" prefix={<Briefcase className="h-3.5 w-3.5" />} clearable />
        <Input placeholder="错误态" error />
        <Textarea placeholder="多行输入" rows={3} showCount maxLength={200} />
        <HelpText text="用于说明字段含义；错误态文案紧邻字段下方。" />
        <Select
          options={[
            { value: "outline", label: "提纲" },
            { value: "script", label: "脚本" },
            { value: "storyboard", label: "分镜", disabled: true },
          ]}
          value={selectValue}
          onChange={setSelectValue}
          clearable
        />
        <Combobox
          multiple
          options={[
            { value: "tag-a", label: "外墙" },
            { value: "tag-b", label: "露台" },
            { value: "tag-c", label: "栏杆" },
          ]}
          value={comboValue}
          onChange={(v) => setComboValue(Array.isArray(v) ? v : [])}
          placeholder="多选标签"
        />
        <Checkbox checked={checkbox} onChange={(e) => setCheckbox(e.target.checked)} label="复选框" description="附带说明文案" />
        <Radio checked label="单选框" />
        <Switch checked={switchOn} onCheckedChange={setSwitchOn} label="开关" />
        <SegmentedControl
          options={[
            { value: "list", label: "列表" },
            { value: "grid", label: "卡片" },
          ]}
          value={segment}
          onChange={setSegment}
        />
      </Section>

      <Section title="浮层与反馈">
        <Button variant="secondary" onClick={() => setDialogOpen(true)}>
          打开对话框
        </Button>
        <Button variant="secondary" onClick={() => setDrawerOpen(true)}>
          打开抽屉
        </Button>
        <Button variant="secondary" onClick={() => setPaletteOpen(true)}>
          打开命令面板
        </Button>
        <Button variant="secondary" onClick={() => toast.success("操作已完成", { description: "这是一条成功提示。" })}>
          成功 Toast
        </Button>
        <Button variant="secondary" onClick={() => toast.error("请求失败", { description: "错误提示需手动关闭。" })}>
          错误 Toast
        </Button>
        <DropdownMenu
          trigger={
            <Button variant="secondary">
              菜单 <Settings className="h-4 w-4" />
            </Button>
          }
          groups={[
            {
              label: "操作",
              items: [
                { id: "rename", label: "重命名", icon: BookOpen },
                { id: "export", label: "导出", icon: Images },
              ],
            },
            {
              label: "危险",
              items: [{ id: "delete", label: "删除", icon: Trash2, danger: true }],
            },
          ]}
        />
        <Banner type="warning" title="NAS 当前离线" description="本地功能继续可用，同步将在连接恢复后自动重试。" actionLabel="检查连接" />
      </Section>

      <Section title="数据展示">
        <Tabs
          items={[
            { id: "outline", label: "提纲" },
            { id: "script", label: "脚本" },
            { id: "storyboard", label: "分镜" },
          ]}
          value={tab}
          onChange={setTab}
        />
        <div className="w-full">
          <Table columns={sampleColumns} data={sampleProjects} rowKey={(row) => row.id} />
        </div>
        <Pagination page={page} pageSize={10} total={57} onPageChange={setPage} />
        <Stepper
          steps={[
            { title: "新建项目", status: "done" },
            { title: "导入素材", status: "active" },
            { title: "生成脚本", status: "upcoming" },
            { title: "审核发布", status: "upcoming" },
          ]}
        />
        <Progress value={68} label="生成进度" />
        <Progress value={null} label="不确定进度" />
        <Timeline
          items={[
            { id: "t1", title: "项目创建", time: "2026-12-28", status: "done" },
            { id: "t2", title: "脚本待审核", time: "2027-01-01", status: "current" },
            { id: "t3", title: "发布", status: "upcoming" },
          ]}
        />
      </Section>

      <Section title="状态徽标与指标">
        <StatusBadge status="ai_running" />
        <StatusBadge status="approval_pending" />
        <StatusBadge status="release_failed" />
        <StatusBadge status="storage_offline" />
        <Badge variant="success" dot>
          已完成
        </Badge>
        <Avatar fallback="策" />
        <MetricValue value={12.4} unit="k" direction="up" prefix="" />
        <MetricValue value={null} unit="k" />
        <ScoreDisplay score={86} dimensions={[{ label: "选题", value: 90 }, { label: "结构", value: null }]} />
        <MoneyDisplay amount={1990} minorUnit={100} />
        <TokenCostDisplay tokens={1280} cost={0.042} />
        <TokenCostDisplay unavailable />
        <TimeText date="2027-01-01T09:30:00" />
        <VersionSwitcher
          versions={[
            { id: "v2", label: "v2 · 当前草稿", status: "version_draft", isCurrent: true, createdAt: "2027-01-01T09:30:00", authorSource: "本地" },
            { id: "v1", label: "v1 · 历史版本", status: "version_history", createdAt: "2026-12-30T15:00:00", authorSource: "本地" },
          ]}
          value={version}
          onSelect={(id) => setVersion(id)}
        />
      </Section>

      <Section title="空 / 加载 / 错误 / 缺失">
        <EmptyState title="暂无项目" description="创建第一个项目，或从历史素材库导入。" />
        <ErrorState code="E_NETWORK" message="加载失败" hint="请检查网络连接后重试。" retryable onRetry={() => toast.info("重试（演示）")} />
        <Skeleton lines={3} />
      </Section>

      <Section title="DiffViewer / ResizableSplit">
        <DiffViewer
          oldText={"第一段\n第二段\n第三段\n第四段\n第五段"}
          newText={"第一段\n第二段（修改）\n第三段\n第四段\n第六段"}
        />
        <div className="h-40 w-full rounded-md border border-border">
          <ResizableSplit
            left={<div className="p-3 text-sm text-secondary">左栏目录</div>}
            right={<div className="p-3 text-sm text-secondary">右栏内容</div>}
          />
        </div>
      </Section>

      <Dialog
        open={dialogOpen}
        onClose={() => setDialogOpen(false)}
        title="确认操作"
        description="对话框内焦点锁定，Esc 关闭，关闭后焦点回收。"
        footer={
          <>
            <Button variant="ghost" onClick={() => setDialogOpen(false)}>
              取消
            </Button>
            <Button onClick={() => { setDialogOpen(false); toast.success("已确认"); }}>确认</Button>
          </>
        }
      >
        <p className="text-sm text-secondary">对话框主体内容。</p>
      </Dialog>

      <Drawer open={drawerOpen} onClose={() => setDrawerOpen(false)} title="详情抽屉" description="右侧抽屉示例。">
        <p className="text-sm text-secondary">抽屉主体内容。</p>
      </Drawer>

      <CommandPalette
        open={paletteOpen}
        onClose={() => setPaletteOpen(false)}
        groups={[
          {
            id: "nav",
            label: "导航",
            items: [
              { id: "g1", label: "项目库", icon: FolderKanban, onSelect: () => toast.info("项目库（演示）") },
              { id: "g2", label: "素材库", icon: Images },
              { id: "g3", label: "脚本任务", icon: Bot },
            ],
          },
          {
            id: "tools",
            label: "工具",
            items: [
              { id: "g4", label: "新建项目", icon: Plus },
              { id: "g5", label: "删除所选", icon: Trash2, danger: true, disabled: true, reason: "无可选内容" },
            ],
          },
        ]}
      />
    </div>
  );
}

/** 开发态组件展示页（生产构建不暴露）。 */
export function ComponentsShowcase() {
  return (
    <ToastProvider>
      <ShowcaseBody />
    </ToastProvider>
  );
}
