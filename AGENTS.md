# Shumi

开始工作、交付及关闭 Issue 前，均须阅读 [PerishLab 交付治理](https://github.com/PerishLab/.github/blob/main/GOVERNANCE.md)；该文档规定全组织通用的 Issue、拉取请求、版本与验收政策，本文件仅规定 Shumi 的权责与硬性边界。

## Question

当自然人同时推进多条本地常驻编码会话时，如何将跨会话复用的决策偏好集中在单一受托主控会话一侧代批常规分叉、仅将未知边界升级给自然人，同时让其余自治工作会话仅通过“发起询问—接收回执”窄接口运行？此前由自然人在多个终端窗口间重复口述同类偏好、手工开窗搬运上下文并充当同步路由器。

## Responsibility

Shumi 是本机、非对称主从隔离的跨会话决策代理与偏好控制面。它负责主控与自治席位的环境角色隔离、终端宿主窗口编排、私有偏好判例账本维护、有门槛询问单与裁决回执持久化、代批审计与纠偏，以及异构本地编码会话的异步唤醒观察。

### Core objects

- **Role**：由进程环境与租约界定的非对称席位角色，仅含 `Steward`（唯一持有偏好账本、窗口派生权与裁决权的主控会话）与 `Peer`（仅持有发起询问与回读自身回执能力的自治工作会话）。
- **Seat / Lease**：`Seat` 是绑定工作目录、任务简报、宿主不可变窗口/面板句柄与运行时会话身份的具名工作槽；`Lease` 是派生时经环境变量注入的单调令牌，用于拒绝过期或残留进程的越位请求。
- **Canon / Precedent**：`Canon` 是仅对 `Steward` 可见的决策偏好账本；每条 `Precedent` 记录作用域（`global`、`stage`、`topic`）、触发冲突情境（`when`）、默认裁决倾向（`prefer`）、必须升级的例外红线（`unless`）、溯源引用（`origin`）、可选到期条件（`expiry`）及生命周期状态（`active`、`retired`、`sunk`）。
- **Inquiry**：由 `Peer` 提交的结构化灰区询问单，包含问题摘要、至少两个互斥候选方案、执行席倾向建议及取证引用，状态区分 `pending`、`settled`、`superseded` 与 `cancelled`。
- **Ruling / Delivery**：`Ruling` 是针对 `Inquiry` 签发的不可变裁决记录（面向 `Peer` 投影为回执），显式标注裁决权威（援引确切 `Precedent` 代批、自然人亲裁或 `Override` 事后纠偏）；`Delivery` 独立记录跨会话唤醒的送达观察（`unsent`、`delivered`、`unknown`、`failed`）。
- **Mux / Runtime**：两根正交适配器轴。`Mux` 封装终端多路复用宿主（`tmux` 与 `bagua`）的静默建窗、存活探针、只读屏幕快照与按不可变 ID 精确关窗；`Runtime` 封装本地交互编码会话（`agy`、`codex` 等）的启动参数组装与异步消息唤醒。

## Invariants

- **单向认知与权限硬隔离**：`Peer` 仅由 `Steward` 经 `Mux` 直接派生，并显式注入 `SHUMI_HOME`、`SHUMI_ROLE=peer`、`SHUMI_SEAT` 与 `SHUMI_LEASE`。在 `Peer` 环境中，除 `checkin`、`ask` 与只读查询本席位 `receipt` 外的一切子命令（含读取或修改 `Canon`、派生席位、裁决与全局巡检）必须 fail-closed 拒绝。失效 `Lease` 的请求一律拒绝。派生 `Peer` 时严禁设置 `HANLIN_DEPTH`，保留其作为独立根协调者调用 `Hanlin` 编队的完整能力。
- **无注入终端编排与不可变寻址**：`Mux` 必须以显式可执行文件、参数列表、工作目录与环境变量直接启动目标程序（如 `tmux new-window -d -c ... -e ... --` 或 `bagua start`），严禁通过交互 shell 拼接命令字符串或 `send-keys` 注入启动指令；默认后台建窗不抢占 `Steward` 焦点。窗口寻址与回收必须绑定宿主不可变身份（`tmux` 的 `@window_id` / `%pane_id` 或 `Bagua` 整数 ID），严禁依赖可变显示序号，防止误关用户自建窗口。`$TMUX` 与 `$BAGUA_SOCKET` 同时存在或均缺失且未显式指定 `--mux` 时必须 fail-closed。
- **判例完备性与机械过期门禁**：每条 `Precedent` 必须同时具备非空的 `when`、`prefer` 与 `unless` 字段，禁止存入无反例边界的自由散文。执行援引判例代批时，CLI 必须机械校验目标 `Precedent` 处于 `active` 且未逾越 `expiry`；已过期、已退役（`retired`）或已下沉至仓库契约（`sunk`）的判例严禁用于代批。
- **询问门槛与先落盘后唤醒**：提交 `Inquiry` 必须至少提供两个互斥选项与明确倾向建议，缺项本地拒绝。`Inquiry`、`Ruling` 及 `Override` 均须在 `radicula-lock` 保护的本地账本原子落盘后，方可发起 `Runtime` 唤醒；唤醒超时或管道异常如实记为 `Delivery::Unknown` 或 `Failed`，严禁隐式丢弃已落盘事实或盲目重放未知副作用。未确认目标席位有效 `Runtime` 会话身份前拒绝跨会话投递。
- **单一原生账本边界**：`Shumi` 仅承载跨会话决策偏好与灰区裁决回执；具体工程任务目标、代码边界、依赖关系与结案验收由 GitHub 原生 Issue/Project 与 `Concord` 独占，严禁在 `Shumi` 中镜像工单看板或托管影子源码树。

## Non-goals

- 替代 `Concord` 的纵向 Issue/Project 规划与 Member 工作树控制面，或替代 `Hanlin` 的下层 `author`/`verifier` 有界交付编队。
- 向 `Peer` 暴露 `Canon` 偏好账本、其他席位状态或窗口编排能力。
- 接管厂商编码 CLI 内部的推理循环、自建 LLM API 网关，或接管厂商内置 swarm。
- 提供跨主机分布式会话调度或外部服务凭据保管（外部凭据统一归 `Runseal`）。

## Authorities

- 原生记录：`PerishLab/shumi` GitHub Issues 与拉取请求记录有界工作、边界变更与验收；规划归受托组织 Project。
- 组织法源：[PerishLab 交付治理](https://github.com/PerishLab/.github/blob/main/GOVERNANCE.md) 与 [封域契约](https://github.com/PerishLab/.github/blob/main/governance/bailiwick.md)。
- 仓库与源码：根级 `plumb.toml` 声明仓库骨架、发布目标与 Ectropy 策略；Rust workspace 位于 `crates/lib` 与 `crates/cli`（依赖方向 `cli -> lib`）。
- 本地状态：账本与锁文件位于 `--home` 或 `SHUMI_HOME`（默认 `plumb::config::data("shumi")`，即 `~/.shumi` 或 `%LOCALAPPDATA%\shumi`）；编码会话原生 transcript 留在各厂商 CLI 自有状态目录。
- 接口语法：`shumi --help` 及各子命令 `--help` 拥有命令与参数语法；`shumi skill --help` 管理受管指引。

## Verification

仓库结构或源码变更须通过以下确定性检查，且 `AGENTS.md` 保持行首唯一 H1 与按序七个规定非空 H2：

```sh
plumb doctor .
ectropy .
plumb guard
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

## Exit

- **Split**：当异构本地编码 CLI 的单会话驻留生命周期与确定性唤醒适配器在 `Shumi` 与 `Hanlin` 间收敛出稳定共享边界（如 `Legatio`）且满足封域立身五条件时，拆出独立底层执行控制封域。
- **Fuse**：若与 `Hanlin` 或 `Santi` 在主控裁决账本、席位租约或本地会话投递契约上出现双主权或高频锁步共变，则按单概念唯一主权合并为唯一公开接口。
- **Retire**：当主流本地编码 Harness 与终端工作区已无厂商锁定地原生提供私有判例代批、单向询问回执隔离及 `unknown` 安全的跨窗口唤醒能力时，归档退役。
