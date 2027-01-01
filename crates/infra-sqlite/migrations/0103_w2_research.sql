-- W2-07：研究基础——研究任务、资料、主张、证据、主张-证据关联、研究报告与版本
-- （docs/04 §5.5、V1.2.4、V1.2.10、V1.2.11；docs/02 RES-001–004；docs/03 §4.5；
--  docs/15 §3.1–3.3；docs/05 §7.6；docs/17 §5.2/§5.3）。
-- 号段：W2 0100–0199；本文件固定不可变（docs/22 附录 D、docs/04 §3.5）。

-- 研究任务（docs/04 §5.5 research_tasks；状态见 docs/02 RES-001、docs/10 §4.1）。
CREATE TABLE research_tasks (
    id              TEXT PRIMARY KEY,
    project_id      TEXT NOT NULL,
    title           TEXT NOT NULL,
    research_question TEXT,
    objective       TEXT,
    scope           TEXT,
    task_status     TEXT NOT NULL DEFAULT 'pending_research'
                    CHECK (task_status IN (
                        'pending_research', 'researching', 'pending_check',
                        'pending_review', 'completed', 'paused', 'abandoned'
                    )),
    revision        INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL,
    archived_at     TEXT,
    deleted_at      TEXT,
    FOREIGN KEY (project_id) REFERENCES content_projects (id) ON DELETE RESTRICT
);

-- 研究资料 / 来源（docs/04 §5.5 research_sources；来源类型见 docs/15 §3.1）。
CREATE TABLE research_sources (
    id                TEXT PRIMARY KEY,
    research_task_id  TEXT NOT NULL,
    source_type       TEXT,
    title             TEXT NOT NULL,
    author            TEXT,
    publisher         TEXT,
    publication_date  TEXT,
    source_url        TEXT,
    doi               TEXT,
    isbn              TEXT,
    document_asset_id TEXT,
    source_status     TEXT,
    created_at        TEXT NOT NULL,
    updated_at        TEXT NOT NULL,
    FOREIGN KEY (research_task_id) REFERENCES research_tasks (id) ON DELETE CASCADE
);

-- 研究主张 / 结论（docs/04 §5.5 research_claims；核查状态见 docs/03 §4.5）。
CREATE TABLE research_claims (
    id                TEXT PRIMARY KEY,
    research_task_id  TEXT NOT NULL,
    claim_text        TEXT NOT NULL,
    confidence_level  TEXT,
    verification_status TEXT NOT NULL DEFAULT 'pending_check'
                    CHECK (verification_status IN (
                        'pending_check', 'checked', 'disputed', 'rejected', 'outdated'
                    )),
    limitations       TEXT,
    created_at        TEXT NOT NULL,
    updated_at        TEXT NOT NULL,
    FOREIGN KEY (research_task_id) REFERENCES research_tasks (id) ON DELETE CASCADE
);

-- 研究证据（docs/04 §5.5 research_evidence；证据等级 A/B/C 见 docs/02 RES-003、docs/15 §3.2）。
CREATE TABLE research_evidence (
    id                  TEXT PRIMARY KEY,
    research_source_id  TEXT NOT NULL,
    evidence_grade      TEXT NOT NULL CHECK (evidence_grade IN ('A', 'B', 'C')),
    methodology         TEXT,
    sample_description  TEXT,
    applicable_scope    TEXT,
    limitations         TEXT,
    verification_status TEXT NOT NULL DEFAULT 'pending_check'
                        CHECK (verification_status IN (
                            'pending_check', 'checked', 'disputed', 'rejected', 'outdated'
                        )),
    created_at          TEXT NOT NULL,
    FOREIGN KEY (research_source_id) REFERENCES research_sources (id) ON DELETE CASCADE
);

-- 主张 ↔ 证据多对多关联（docs/04 §5.5 claim_evidence_links、V1.2.10）。
-- 支持关系见 docs/02 RES-003：支持 / 反驳 / 条件性关联 / 暂时无法判断。
CREATE TABLE claim_evidence_links (
    id             TEXT PRIMARY KEY,
    claim_id       TEXT NOT NULL,
    evidence_id    TEXT NOT NULL,
    support_type   TEXT NOT NULL CHECK (support_type IN (
                       'supports', 'contradicts', 'conditional', 'inconclusive'
                   )),
    relevance_note TEXT,
    UNIQUE (claim_id, evidence_id, support_type),
    FOREIGN KEY (claim_id)  REFERENCES research_claims (id)  ON DELETE CASCADE,
    FOREIGN KEY (evidence_id) REFERENCES research_evidence (id) ON DELETE CASCADE
);

-- 研究报告聚合根（docs/04 §5.5 research_reports；current_version_id 归属由服务层校验，
-- 与 script_versions 同口径，不在数据库层建循环外键）。
CREATE TABLE research_reports (
    id                TEXT PRIMARY KEY,
    research_task_id  TEXT NOT NULL,
    title             TEXT NOT NULL,
    current_version_id TEXT,
    report_status     TEXT NOT NULL DEFAULT 'draft'
                      CHECK (report_status IN ('draft', 'in_review', 'approved')),
    revision          INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
    created_at        TEXT NOT NULL,
    updated_at        TEXT NOT NULL,
    FOREIGN KEY (research_task_id) REFERENCES research_tasks (id) ON DELETE CASCADE
);

-- 研究报告版本（docs/04 §5.5 research_report_versions；不可变，恢复只生成新版本，
-- 记录恢复来源，见 docs/05 §7.6）。
CREATE TABLE research_report_versions (
    id                      TEXT PRIMARY KEY,
    report_id               TEXT NOT NULL,
    version_number          INTEGER NOT NULL CHECK (version_number >= 1),
    content                 TEXT NOT NULL,
    restored_from_version_id TEXT,
    created_by              TEXT,
    created_at              TEXT NOT NULL,
    UNIQUE (report_id, version_number),
    FOREIGN KEY (report_id) REFERENCES research_reports (id) ON DELETE CASCADE
);

-- 选题 ↔ 研究任务 / 报告关联（docs/17 §5.2 topic_link_research；关联保留，不删原记录）。
CREATE TABLE topic_research_links (
    id                TEXT PRIMARY KEY,
    topic_id          TEXT NOT NULL,
    research_task_id  TEXT,
    research_report_id TEXT,
    relation_type     TEXT NOT NULL DEFAULT 'linked',
    created_at        TEXT NOT NULL,
    CHECK (research_task_id IS NOT NULL OR research_report_id IS NOT NULL),
    FOREIGN KEY (topic_id)        REFERENCES topics (id)              ON DELETE CASCADE,
    FOREIGN KEY (research_task_id)  REFERENCES research_tasks (id)   ON DELETE CASCADE,
    FOREIGN KEY (research_report_id) REFERENCES research_reports (id) ON DELETE CASCADE
);

CREATE INDEX idx_research_tasks_project ON research_tasks (project_id);
CREATE INDEX idx_research_tasks_status ON research_tasks (task_status);
CREATE INDEX idx_research_sources_task ON research_sources (research_task_id);
CREATE INDEX idx_research_sources_doi ON research_sources (doi);
CREATE INDEX idx_research_claims_task ON research_claims (research_task_id, verification_status);
CREATE INDEX idx_research_evidence_source ON research_evidence (research_source_id);
CREATE INDEX idx_claim_links_claim ON claim_evidence_links (claim_id);
CREATE INDEX idx_claim_links_evidence ON claim_evidence_links (evidence_id);
CREATE INDEX idx_research_reports_task ON research_reports (research_task_id);
CREATE INDEX idx_research_report_versions_report ON research_report_versions (report_id);
CREATE INDEX idx_topic_research_links_topic ON topic_research_links (topic_id);
