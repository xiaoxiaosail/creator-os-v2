-- W2-11 分镜版本级乐观锁（W0 裁决 W0-2027-01-02-04 §四，方案 A：版本级 revision）。
-- 口径：docs/04 §5.6；`revision` 为 OCC 计数器，与不可变身份标识 `version_number` 分离；
-- 新建 / 恢复版本 `revision = 0`；镜头增删改 / 重排成功后 `revision + 1`。
-- 不改已合并迁移；本迁移为追加列，既有行回填默认 0。

ALTER TABLE storyboard_versions ADD COLUMN revision INTEGER NOT NULL DEFAULT 0;
