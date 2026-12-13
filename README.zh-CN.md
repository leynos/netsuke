<!-- markdownlint-disable MD013 MD033 MD041 -->

<div align="center">

[English](README.md) | [Deutsch](README.de.md) | [Español](README.es.md) |
[Français](README.fr.md) | [日本語](README.ja.md) |
[Português do Brasil](README.pt-BR.md) | [简体中文](README.zh-CN.md)

</div>

<!-- markdownlint-enable MD013 MD033 MD041 -->

# 🧵 Netsuke

[![Ask DeepWiki](https://deepwiki.com/badge.svg)](
https://deepwiki.com/leynos/netsuke)

*一个友好的构建系统编译器：输入YAML和Jinja，输出Ninja。*

Netsuke能将易读的`Netsukefile`转换为经过验证的静态Ninja构建图
，它把动态工作保留在更高层级的清单中，并将快速的增量执行交给
[Ninja](https://ninja-build.org/)完成。

网站：<https://df12.studio/netsuke>

______________________________________________________________________

## 为什么选择Netsuke？

- **可读的清单**：使用YAML描述规则、目标、依赖项和默认值，而非对制表符敏感的语言。
- **动态规划**：在Netsuke创建构建图之前，使用Jinja变量、宏、
  `foreach`、`when`和glob匹配。
- **静态执行**：在运行任何构建命令之前，检查生成的Ninja文件或渲染构建图。
- **实用的诊断信息**：获取具备源码感知能力的错误、本地化输出、进度报告，以及规范的
  `--json`机器可读命令输出。
- **不限定工具链**：对Rust、C、Python、Web项目，或任何可以通过命令构建的内容，都使用同一套清单模型。

______________________________________________________________________

## 快速开始

### 前提条件

Netsuke需要位于`PATH`中的[Ninja](https://ninja-build.org/)。下文的Linux软件包会自动安装它。

若从源码构建Netsuke，还需要[`rust-toolchain.toml`](rust-toolchain.toml)中锁定的带日期Rust
nightly工具链；在检出的仓库中`rustup`会自动安装它。Netsuke使用Polonius借用检查器构建，该检查器在稳定之前将持续保持nightly专属，参见[ADR-0006](docs/adrs/adr-0006-adopt-the-polonius-borrow-checker-on-a-pinned-nightly-toolchain.md)。使用预构建的二进制文件或软件包时，完全不需要Rust工具链。

### 安装

Netsuke
v0.1.0可从crates.io获取；若可以使用[`cargo binstall`](https://github.com/cargo-bins/cargo-binstall)，则优先使用它：它会获取预构建的发行版二进制文件，从而避免下文提到的工具链要求。

```sh
cargo binstall netsuke-build
```

改为从注册表构建时是在仓库检出之外运行的，因此不会自动应用锁定的工具链；需要显式选择该工具链：

```sh
rustup toolchain install nightly-2026-11-10
cargo +nightly-2026-11-10 install netsuke-build
```

预构建的安装程序可从
[v0.1.0 GitHub release](https://github.com/leynos/netsuke/releases/tag/v0.1.0)
获取：

| 平台    | 架构                                | 软件包                          |
| ------- | ----------------------------------- | ------------------------------- |
| Linux   | x86-64（`amd64`）和Arm64（`arm64`） | Debian（`.deb`）和RPM（`.rpm`） |
| macOS   | Intel x86-64和Apple silicon Arm64   | 安装包（`.pkg`）                |
| Windows | x64和Arm64                          | Windows Installer（`.msi`）     |

Linux和macOS软件包会安装`netsuke`的手册页，以及Bash、Zsh和Fish的shell补全脚本。Linux软件包还声明`ninja-build`为依赖项；使用macOS或Windows安装程序时，请单独安装Ninja。

Windows
MSI会安装到`C:\Program Files\netsuke`，附带PowerShell帮助和补全，并且不会更新`PATH`。
它会就地升级v0.1.0-beta4安装，并将其移出`C:\Program Files (x86)\netsuke`；请删除仍指向旧目录的`PATH`条目。

安装程序包不附带校验和文件；`cargo binstall`使用的归档文件则附带。关于平台专属命令、shell补全设置以及[Windows设置](docs/users-guide.md#complete-windows-setup)，参见[用户指南](docs/users-guide.md#install-netsuke)。

要使用Cargo安装当前的源码检出：

```sh
git clone https://github.com/leynos/netsuke.git
cd netsuke
cargo install --path .
```

在Linux上，从检出的仓库构建时会使用[`mold`](https://github.com/rui314/mold)链接，因此请先安装它：`make install-build-tools`会将锁定的发行版解压到`~/.local/bin`，随后该目录必须位于`PATH`中。macOS和Windows不需要额外准备。[用户指南](docs/users-guide.md#build-from-a-source-checkout)说明了构建标准以及如何不使用它。

### 你的第一次构建

创建一个新目录，并添加一个名为`Netsukefile`的文件：

```yaml
netsuke_version: "1.0.0"

targets:
  - name: hello.txt
    command: "echo 'Hello from Netsuke!' > hello.txt"

defaults:
  - hello.txt
```

运行Netsuke，然后查看结果：

```sh
netsuke
cat hello.txt
```

第二条命令会打印`Hello from Netsuke!`；关于变量、模板和`foreach`，参见
[快速入门指南](docs/quickstart.md)，然后可使用
[模板标准库指南](docs/stdlib-yaml-and-jinja-guide.md)
了解每一个路径、集合、文件系统、时间、命令、环境、glob和网络辅助函数。

______________________________________________________________________

## 真实世界中的Netsukefile

Netsuke的发布准入金丝雀是三个持续维护的下游仓库，它们各自的`Netsukefile`清单会运行真实的质量门禁。
这些示例展示了Netsuke如何编排现有的Rust、Python、文档和跨平台工作流，而不仅仅是小型合成清单。

| 下游示例          | 固定清单                                                                                                               | 展示内容                                                                                             |
| ----------------- | ---------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| Repovec Appliance | [`Netsukefile`](https://github.com/leynos/repovec-appliance/blob/e8f9d709a53f504344230ef52298aeb20b5b7721/Netsukefile) | 串行`all`聚合；整个工作区的格式化、静态检查和测试；在不执行Cargo验证构建的情况下创建`repovec-core`包 |
| MXD               | [`Netsukefile`](https://github.com/leynos/mxd/blob/737048017901868a885ae23dcd4c0473242eb765/Netsukefile)               | 由`MXD_BACKEND`选择的PostgreSQL、SQLite和`wireframe-only`通道，特性通道之间互不干扰                  |
| OrthoConfig       | [`Netsukefile`](https://github.com/leynos/ortho-config/blob/2e5c291a53720057d539fb4773efdbf25232f59f/Netsukefile)      | Rust、Python、Markdown和生成配置的混合门禁，包括原生Windows和PowerShell验证                          |

这些链接将每个清单固定到其金丝雀运行的修订版本，而不是仓库当前的默认分支。
[发布准入迁移金丝雀](docs/release-admission-canaries.md)文档说明了固定修订版本、如何运行金丝雀、它们有意的迁移边界以及与发布准入的关系
（[#598](https://github.com/leynos/netsuke/issues/598)、 [PR #780](https://github.com/leynos/netsuke/pull/780)）。

在拉取请求中，相同的金丝雀仅在拉取请求被标记为可供审阅或重新打开时运行。
它们是建议性检查，绝不会阻止合并，因此单个金丝雀作业可能失败，而聚合工作流仍报告成功。
发布是fail-closed的：只有在发布提交上所有金丝雀都通过时，才会准入发布。
这些清单是真实编排的持续维护示例，并不证明某次具体运行已经通过；
建议性检查的行为见[CI调查](https://github.com/leynos/netsuke/issues/1248)。

______________________________________________________________________

## 功能

Netsuke v0.1.0提供以下功能：

- YAML 1.2清单解析，包含重复键检测和模式验证；
- Jinja变量、宏、`foreach`、`when`
  、glob匹配、环境辅助函数、可执行文件发现，以及可选启用的网络辅助函数；
- 可复用的规则、目标、操作、默认值，以及显式、隐式和仅顺序依赖项，包括无需配方的仅依赖聚合；
- 通过`netsuke help targets`进行目标和操作发现，包括不渲染配方的条件性条目；
- 具有确定性的中间构建图，包含重复输出、缺失规则和循环依赖检查；
- 默认通过Windows PowerShell执行Windows传统配方，并提供显式选用的Git
  Bash或MSYS2兼容路径；
- Ninja文件的生成与执行，以及`clean`和独立清单生成；
- 可选启用的`console: true`目标，可实时显示长时间运行任务的输出，以及用于必须按顺序运行的步骤的`dependency_order: serial`；
- 可复现的依赖图，格式为Graphviz DOT或自包含、无障碍的HTML；
- 分层配置、本地化输出、无障碍偏好设置、进度报告、阶段耗时，以及带版本号的JSON结果或诊断信息；
- 发行软件包中的shell补全、手册页和PowerShell帮助；
- 有界的清单求值、由操作者控制的网络与`env()`访问策略
  ，以及有界的文件读取过滤器；
- 单元测试、行为测试、集成测试、属性测试、快照测试，以及初步的Kani验证覆盖。

确定性输出是一项已发布的保证：在清单、环境、平台、配方 shell 选择和 Netsuke
版本固定时，`netsuke generate` 会生成逐字节相同的输出，包括所有 dyndep
附属文件。跨 Netsuke 版本、跨平台或跨 shell
选择的字节稳定性**不予**保证。[确定性契约](docs/adrs/adr-0030-ninja-emission-determinism-contract.md)阐述了该保证、其前提条件以及排除项。

______________________________________________________________________

## 安全与命令插值

`Netsukefile`会执行命令，也可以使用有副作用的模板辅助函数。请像对待
`Makefile`一样谨慎：运行不受信任的清单之前先进行审查。Netsuke可以减少
某些引号错误，但它不是沙箱。在POSIX shell路径中，你写入的反引号对
如果用于命令替换，就会由shell执行。

**Netsuke无法防护的内容。** 手写反引号和 `$( … )` 都可以执行命令。
在Unix上，Ninja会将命令文本传给 `sh -c`；Netsuke不会清理这些文本。

**模板中的值不会自动加引号。** 任意Jinja值、`raw` 块和手写shell片段
都会成为普通配方文本。不要将不受信任的值插入shell命令：路径占位符的
加引号处理无法保护这些值。

**Netsuke会改写什么。** 只有 `{{ ins }}` 和 `{{ outs }}` 是Netsuke 标记。
`command:` 和 `script:` 配方使用相同的标记集合。下表中的所有 美元符号形式以及
`$PATH` 在两种配方中仍然是shell变量。Netsuke会为
Ninja将美元符号加倍，使所选shell收到的内容保持不变；它不会暴露Ninja
自身的规则变量 `$in` 和 `$out`。

表1：会被改写为输入或输出路径的形式（`yes` 表示在配方的有效文本中改写；
请参阅下方说明）。

| 形式                                                | `command:`  | `script:`   |
| --------------------------------------------------- | ----------- | ----------- |
| `{{ ins }}`                                         | yes[^inert] | yes[^inert] |
| `{{ outs }}`                                        | yes[^inert] | yes[^inert] |
| `$in`, `$out`, `$ins`, `$outs`, `$input`, `$output` | no          | no          |

[^inert]: 在 POSIX 和 Bash 路径中，Netsuke 会将注释和 heredoc 正文中的标记原样
    复制为内部令牌，而不会展开；heredoc 分隔符中的标记会展开。关于 heredoc 分隔符和
    正文的规则（包括 Netsuke 拒绝的形式），请参阅
    [用户指南中的安全边界](docs/users-guide.md#review-the-safety-boundary)。
    PowerShell 的
    `command:` 和 `script:` 配方都会拒绝单引号或双引号字符串、here-string、`$()`
    以及反引号后紧跟的标记。紧邻 PowerShell 识别为单引号的字符（包括排版引号）
    或另一个标记的标记也会被拒绝，因为独立的单引号字面量可能与相邻字符串或参数文本合并。
    PowerShell 脚本不会将注释视为不活跃区域：普通注释
    文本后仍可插入未加引号的标记，但注释边界或 token 内的 `#` 后出现会影响扫描器的
    语法时，后续标记可能被安全地拒绝。这包括块注释起始符、引号、反引号和替换语法。
    注释中的撇号也可能导致后续标记被拒绝。
    PowerShell 的排版引号也会导致后续标记被安全地拒绝。`--%` 后的原生命令字面
    参数区域会拒绝标记，直到下一个换行符或管道符；之后会恢复扫描。分号不会结束
    该区域。请勿在 POSIX 和 Bash
    注释或 heredoc 正文中使用标记：内部令牌可能会保留在生成的配方中。

例如，若已有 `input.txt`，以下POSIX清单会将其内容复制到 `output.txt`，
并检查shell的 `PATH` 是否非空：

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input.txt
    command: 'cat {{ ins }} > {{ outs }} && test -n "$PATH"'
defaults: [output.txt]
```

**Netsuke会为哪些内容加引号。** 只有Netsuke自己的路径替换会自动进行
shell加引号。POSIX和Bash使用 `shell-quote` 及基于上下文的编码；
PowerShell仅在不带引号的位置将路径编码为单引号字面量。这种编码在已有的
PowerShell字符串内部并不安全。若已有
`input file.txt`，以下POSIX示例会将输入路径作为一个参数传递，并生成
`output.txt`：

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input file.txt
    command: 'cat {{ ins }} > {{ outs }}'
defaults: [output.txt]
```

**反引号与命令替换。** POSIX和Bash中，Netsuke会拒绝位于反引号命令
替换中的标记；所有shell路径中也会拒绝位于 `$( … )` 中的标记，两条
规则均适用于两种配方。PowerShell使用反引号作为转义符；两种配方中，
反引号后紧跟的标记和 `$( … )` 中的标记都会被拒绝。这一标记边界是明确
保证的不变量。

此外，POSIX和Bash的 `command:` 配方目前会拒绝替换后反引号总数为奇数
的命令。这项保守计数也包括单引号内的反引号；它不是shell解析器。 `script:`
配方和PowerShell不执行此计数。未来版本可能在不造成破坏性
变更的情况下接受更多内容。作者写入且反引号成对的命令替换仍可使用。

以下POSIX清单会在Ninja运行前被拒绝，因为其中的标记位于反引号命令替换内部。 运行
`netsuke --locale en-GB generate` 可查看原因：默认的人类可读输出会指出
`Invalid command interpolation:`，其后是
`recipe marker inside a protected shell region`。诊断不会重复命令内容，
因为渲染后的命令可能已包含从环境解析出的值。

```yaml
netsuke_version: '1.0.0'
targets:
  - name: output.txt
    sources: input.txt
    command: 'echo `cat {{ ins }}` > {{ outs }}'
defaults: [output.txt]
```

**`shlex` 检查。** POSIX和Bash的 `command:` 配方在替换后必须通过 `shlex::split`
，否则会在转换为中间表示时收到相同的本地化诊断。`script:`
配方和PowerShell跳过此检查。Netsuke不会执行返回的令牌。`shlex` 不会
进行展开，并将反引号视为普通字符：通过检查并不意味着命令安全。不要
将它用作注入检查。

拒绝行为属于可观察契约的一部分，但确切的可接受输入集合不属于稳定性
承诺：它取决于构建Netsuke时解析到的 `shlex` 版本。未来版本接受以前拒绝
的文本不属于破坏性变更；拒绝以前接受的文本则是缺陷，应记录在变更日志
中，而不是作为策略变更处理。

**稳定性与延伸阅读。** Netsuke尚未达到1.0；接口仍可能变化。上述有限
保证并不意味着任意配方都是安全的。shell路径的具体机制见
[用户指南中的安全边界](docs/users-guide.md#review-the-safety-boundary)，
相关决策见[ADR-0027](docs/adrs/adr-0027-command-placeholder-contract.md)。

______________________________________________________________________

## 发布与开发状态

Netsuke
v0.1.0是首个正式版本，可用于日常的本地构建。这并不代表Netsuke已经完成，也不代表每个接口都已稳定：编译器管线和普通本地构建工作流已相当完善，但命令行界面、配置词汇和高级配方模型仍处于预稳定阶段。

在自动化流程中锁定Netsuke的版本号，并预期在1.0版本发布之前，部分命令名称、标志、诊断模式和清单细节可能发生变化。

v0.1.0的已知限制：

- 配方仍然是shell字符串：Unix脚本使用`/bin/sh -e`
  ，Windows传统配方默认使用Windows
  PowerShell，Windows的Bash兼容路径需要显式选用；结构化的可执行文件参数和配方环境映射尚未实现；
- 编译器自动生成的依赖导入（例如GCC depfile）已在计划之中，但尚未纳入清单模型；
- `--json`会为每条命令精确输出一份带版本号的结果或诊断文档
  ，但其模式在1.0版本之前仍可能变化；
- 无障碍功能仍需通过辅助技术进行验证。

正在从v0.1.0的某个beta版本升级？
[迁移指南](docs/v0-1-0-migration-guide.md)按你所使用的beta版本列出了需要修改的内容。大多数清单会遇到的变化是：
`$in`和`$out`现在在所有配方中都是普通的shell变量；Netsuke的路径替换请使用`{{ ins }}`和`{{ outs }}`。

详见[安全与命令插值](#安全与命令插值)以及
[用户指南中的安全边界](docs/users-guide.md#review-the-safety-boundary)。

______________________________________________________________________

## 未来规划

v0.1.0之后的工作将围绕三个优先事项展开：

1. **稳定命令行契约**：加固规范的命令与标志名称、非交互式安全保障、稳定的退出状态、有边界的输出，以及带版本号的
   `--json`文档。
2. **让配方更安全、更清晰**：加入结构化的可执行文件参数、环境映射、编译器依赖导入，以及更好的条件性操作反馈。
3. **增强可信度**：扩大Kani和属性测试的覆盖范围，使用辅助技术验证无障碍性，并为终端渲染添加回归测试覆盖。

更长期的工作将探索机器可读上下文、配置文件、运行历史、产物交付，以及面向人类和智能体工作流的本地优先反馈；详细顺序和当前进度参见
[路线图](docs/roadmap.md)。

______________________________________________________________________

## 了解更多

- [快速入门指南](docs/quickstart.md)：五分钟内构建出成果。
- [用户指南](docs/users-guide.md)：清单与命令参考。
- [模板标准库指南](docs/stdlib-yaml-and-jinja-guide.md)：每个Jinja辅助函数及其示例。
- [迁移指南](docs/v0-1-0-migration-guide.md)：从v0.1.0的beta版本升级。
- [设计文档](docs/netsuke-design.md)：架构与设计理念。
- [开发者指南](docs/developers-guide.md)：开发工作流与质量门禁。
- [路线图](docs/roadmap.md)：已完成的基础工作与计划中的工作。

______________________________________________________________________

## 许可证

ISC：详情参见[LICENSE](LICENSE)。

______________________________________________________________________

## 贡献指南

欢迎贡献；请先阅读[开发者指南](docs/developers-guide.md)，自动化贡献者还应遵循
[AGENTS.md](AGENTS.md)。
