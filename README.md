# MetaShark for Ferrofin

为电影、剧集和季度提供豆瓣元数据，和 Ferrofin 内置的 TMDb 搭配使用。插件使用 Ferrofin WASM 接口 `ferrofin:plugin@0.5.0`，兼容 Ferrofin 1.6 系列。

## 安装与更新

在控制台的插件仓库中添加以下地址，再从目录安装 **MetaShark** 并重启 Ferrofin。

```text
https://raw.githubusercontent.com/finalpi/ferrofin-plugin-metashark/gh-pages/manifest.json
```

也可从 [Releases](https://github.com/finalpi/ferrofin-plugin-metashark/releases/latest) 下载 `ferrofin_plugin_metashark.wasm`，放到 Ferrofin 数据目录的 `plugins/` 下，重启后启用。使用仓库安装可通过 Ferrofin 的插件更新任务获取新版本。升级时只保留一份相同 GUID 的组件。

在“控制台 → 媒体库”编辑目标库，按媒体类型勾选 **MetaShark**，分别调整元数据与图片的顺序。已有本地 NFO 和锁定字段优先。建议先刷新一个条目检查结果。插件设置页的“查询预览”只查询来源。

## 刮削规则

- 优先读取 `DoubanID`、`Douban` 和 `MetaSharkID=Douban_数字`，也可在文件或目录名写 `[douban-1292052]`。返回豆瓣和 MetaShark 两种 ID，兼容旧库。
- 自动搜索核对名称、影片类型和可用的年份。多个同名候选会跳过。第一季可按剧名检索，其他季度请使用该季的豆瓣 ID，避免错配。
- 按配置提供中文简介、年份、评分、类型、标签、大图海报和横版剧照。豆瓣公开网页使用的接口可能变更、限流或拒绝图片请求。
- 推荐在电影、剧集和季度的元数据下载器中把 **MetaShark** 放在 **TheMovieDb** 前面，图片获取器也同时勾选两者。分集由 **TheMovieDb** 提供。豆瓣图片服务器返回 418 时，后续图片源仍能补齐。无需向插件提供 TMDb 密钥。
- 仅访问 `movie.douban.com`、`m.douban.com` 和图片域名 `*.doubanio.com`，使用公开数据，无需账号或 Cookie。

## 中文标题

0.2.0 起，启用“提供中文标题”后，支持扩展接口的 [Ferrofin 服务器](https://github.com/finalpi/ferrofin) 可在一次刮削中读取标题和简介。关闭该选项仅停止提交标题。旧版服务端可继续使用基础元数据接口。标题使用媒体库原有的优先级、字段锁和刷新规则。仅刷新目标条目即可验证。

## 构建

安装 Rustup，使用仓库中固定的 Rust 工具链和 wasm32-wasip2 目标。

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
bash build.sh
```

产物位于 `dist/`。主分支的新版本通过 GitHub Actions 测试、发布 WASM 和更新含 SHA-256 的安装清单。发布前修改 `Cargo.toml` 和 `Cargo.lock` 中的插件版本。

基于 [Ferrofin 官方插件模板](https://github.com/mangoleaf/ferrofin-plugin-template) 独立实现，使用 MIT 许可。配置页和查询接口限管理员操作。
