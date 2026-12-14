# HGOJ v3.20.0 技术设计：多主题体系

> **版本**：`v3.20.0`（MINOR） ｜ **日期**：2026-12-13
> **需求**：[PRD](PRD.md) ｜ **实施清单**：[TASKS](TASKS.md) ｜ **发布说明**：[RELEASE_NOTES](RELEASE_NOTES.md)

---

## 1. 设计总览

```text
后端                                        前端
ThemeId (domain, 唯一枚举)                   constants/themes.ts (THEME_IDS / 元数据)
  ├── migrations/0020_default_theme.sql        ├── styles/tokens.css       基础令牌 + classic
  ├── SiteSettings.default_theme               ├── styles/themes/*.css     5 主题差异覆盖
  ├── GET /site (公开只读)                     ├── stores/theme.ts         mode × themeId × 站点默认
  └── PATCH /admin/settings (Admin)            ├── index.html 首屏脚本
                                               ├── ThemeSwitcher（明暗三档）/ Panel / PreviewCard
                                               ├── CodeEditor + codeEditorTheme.ts
                                               └── AdminSettingsView + SiteAppearanceTab
```

- 视觉状态由 `<html data-theme="classic|geek|paper|solarized|nord">` 与 `.dark` 两个正交维度决定。
- 主题 id 在后端 `hgoj_domain::ThemeId` 与前端 `THEME_IDS` 各维护一份常量，值固定，测试锁死。
- 用户偏好只存本机；站点默认存数据库，经 `/api/v1/site` 下发。

---

## 2. 主题模型与选择器

### 2.1 后端 `ThemeId`

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum ThemeId {
    #[default]
    Classic,
    Geek,
    Paper,
    Solarized,
    Nord,
}
```

- `as_str()` / `parse(&str) -> Option<Self>` / `Default = Classic`。
- 数据库读取：未知字符串回退 `Classic`（`ThemeId::parse` 返回 `None` 时忽略）。
- API 写入：`Option<ThemeId>` 反序列化失败由 axum 返回 4xx。
- 前端非法缓存值同样回退 `classic`。

### 2.2 CSS 选择器规则（关键）

主题文件必须同时覆盖正式页面与主题卡片预览，并严格区分明暗：

```css
:is(html[data-theme='geek']:not(.dark), [data-theme-preview='geek']:not(.dark)) {
  /* 亮色差异令牌 + Element Plus 亮色阶 */
}

:is(html[data-theme='geek'].dark, [data-theme-preview='geek'].dark) {
  /* 暗色差异令牌 + Element Plus 暗色阶 */
}
```

- 不能只写 `html[data-theme='geek']`：它与 `html.dark` 同特异性，暗色令牌会被亮色覆盖，只能靠源顺序，脆弱。
- `:is()` 的特异性取参数中最高者：正式页面亮色 `(0,2,1)`、暗色 `(0,2,1)`，均高于 `html.dark (0,1,1)` 与 `:root (0,1,0)`。
- 预览作用域 `[data-theme-preview]` 单独构成 `(0,2,0)`，可覆盖祖先继承值。
- `tokens.css` 的基础暗色块选择器改为 `:is(html.dark, [data-theme-preview].dark)`，让暗色预览获得基础暗色令牌，避免复制整份暗色令牌。

### 2.3 导入顺序

`theme.css` 固定顺序：

```css
@import './tokens.css';
@import './themes/classic.css';
@import './themes/geek.css';
@import './themes/paper.css';
@import './themes/solarized.css';
@import './themes/nord.css';
@import './element.css';
@import './base.css';
@import './utilities.css';
```

- 主题文件在 `tokens.css` 之后、`element.css` 之前；Element Plus 变量桥接由 `element.css` 提供经典默认值，主题文件用更高特异性覆盖。
- `element-plus/theme-chalk/dark/css-vars.css` 在 `main.ts` 中先于 `theme.css` 导入，`html.dark` 与主题暗色选择器均能覆盖它。

---

## 3. 令牌分层

### 3.1 `tokens.css`（唯一基础令牌源）

保留现有全部令牌与经典主题亮 / 暗值，新增：

| 令牌 | 亮色（classic） | 暗色（classic） |
| --- | --- | --- |
| `--font-heading` | `var(--font-sans)` | 同左 |
| `--meta-theme-color` | `#ffffff` | `#111827` |
| `--code-bg` | `#f8fafc` | `#111827` |
| `--code-text` | `#0f172a` | `#f1f5f9` |
| `--code-gutter-bg` | `#f1f5f9` | `#1e293b` |
| `--code-gutter-text` | `#94a3b8` | `#64748b` |
| `--code-selection` | `rgba(37, 99, 235, 0.18)` | `rgba(96, 165, 250, 0.24)` |
| `--code-active-line` | `rgba(15, 23, 42, 0.04)` | `rgba(255, 255, 255, 0.05)` |
| `--code-keyword` | `#7c3aed` | `#c084fc` |
| `--code-string` | `#16a34a` | `#86efac` |
| `--code-comment` | `#94a3b8` | `#64748b` |
| `--code-number` | `#d97706` | `#fbbf24` |
| `--code-function` | `#2563eb` | `#60a5fa` |
| `--code-type` | `#0891b2` | `#22d3ee` |
| `--code-operator` | `#db2777` | `#f472b6` |
| `--code-punctuation` | `#64748b` | `#94a3b8` |
| `--code-variable` | `#0f172a` | `#f1f5f9` |
| `--code-invalid` | `#dc2626` | `#f87171` |

### 3.2 `styles/themes/*.css`

- 每套主题只覆盖差异项：表面 / 边框 / 文字 / 品牌 / 焦点 / 圆角 / 阴影 / 字体 / 代码语法色 / Element Plus 主色阶。
- 未覆盖项继承 `tokens.css`。
- 语义色（判题、难度、奖牌、Rating、积分、热力图）按主题选择性覆盖：
  - 极客：保留基础语义色，只调整表面 / 边框 / 主色 / 形状。
  - 纸感：轻微降低饱和度并偏暖。
  - Solarized / Nord：映射到各自色板，同时修正正文与边框对比度。
- 新增 `--meta-theme-color`，供运行时写 `meta[name=theme-color]`。

### 3.3 字体与形状

| 主题 | `--font-heading` | 圆角 | 阴影 |
| --- | --- | --- | --- |
| classic | `var(--font-sans)` | 现有尺度 | 现有尺度 |
| geek | `var(--font-mono)`，body 也用等宽栈 | 全部 `0` | 全部 `none` |
| paper | `'Iowan Old Style', 'Palatino Linotype', Palatino, 'Songti SC', 'Noto Serif SC', Georgia, serif` | 2 / 3 / 4 / 6 / 8 / 999 | 暖色低透明度 |
| solarized | `var(--font-sans)` | 现有尺度 | 现有尺度 |
| nord | `var(--font-sans)` | 现有尺度 | 冷色低透明度 |

- 不引入 Web 字体，全部使用系统字体。
- `base.css` 的 `h1–h4` 与页面标题接入 `var(--font-heading)`；classic 下两者相等，观感不变。

---

## 4. Element Plus 色阶

- `element.css` 保留经典主题静态色阶，不改现有值。
- 其他主题在各自文件中覆盖 `--el-color-primary` 及其 `light-3/5/7/8/9` 与 `dark-2`。
- 颜色生成规则：亮色 `light-N = mix(base, #ffffff, N/10)`，`dark-2 = mix(base, #000000, 0.2)`；暗色 `light-N = mix(base, bg-surface, N/10)`，`dark-2 = mix(base, #ffffff, 0.2)`。
- 新增 `frontend/scripts/gen-element-shades.mjs`，输入主题基础色与暗色表面色，输出可直接粘贴到主题 CSS 的色阶块。脚本不进入运行时，不使用 `color-mix()`，兼容较老 WKWebView。
- 主题语义色（success / warning / danger / info）沿用经典基础色时不重复生成；若未来主题改变基础色，同样用脚本生成并覆盖。
- 实心按钮、复选框 / 单选勾选、开关滑块与分页活跃项的文字/图标色桥接到 `--text-on-brand`；Element Plus 默认写死白色，会在极客暗色等浅主色主题下变成白字白底。
- 已确认 `dark/css-vars.css` 先于 `theme.css` 导入，主题暗色选择器特异性更高。

---

## 5. 运行时、缓存与首屏

### 5.1 存储键

| 键 | 含义 | 说明 |
| --- | --- | --- |
| `hgoj_theme` | 明暗模式 `light/dark/system` | 沿用现有键，不破坏老用户 |
| `hgoj_theme_id` | 用户显式选择的主题 id | 存在即表示不跟随站点默认 |
| `hgoj_site_theme` | 上次从 `/api/v1/site` 获取的 `default_theme` | 仅用于首屏减少闪烁 |

### 5.2 Theme Store

```ts
state: mode, themeId, isDark, explicitTheme, siteTheme
initTheme()            // 读取 mode + 显式主题 + 站点默认缓存，解析并应用
setMode(next)          // 更新 mode，应用，广播
setTheme(id)           // 显式选择，写 hgoj_theme_id，应用，广播
followSiteDefault()    // 删除显式标记，切到 siteTheme，应用，广播
applySiteDefault(id)   // 更新缓存；未显式选择时应用
applyResolved()        // data-theme + dark + color-scheme + meta theme-color
```

- `applyResolved()` 从 `getComputedStyle(document.documentElement).getPropertyValue('--meta-theme-color')` 读取地址栏颜色；空值回退主题元数据。
- 广播消息扩展为 `{ type: 'theme_changed', mode, theme }`，`DesktopSyncMessage` 同步扩展；工作台监听后同时同步明暗与主题。
- 不引入新实时通道：站点默认变更由 `App.vue` 在 `auth.site.default_theme` 变化时应用。

### 5.3 首屏脚本

`index.html` 内联脚本：

1. 读取 `hgoj_theme` 计算明暗（保持现有逻辑）。
2. 读取 `hgoj_theme_id`，不存在则读 `hgoj_site_theme`，校验是否为 5 个合法 id。
3. 立即设置 `data-theme`、`dark`、`color-scheme` 与 `theme-color`。
4. `head` 内联中性暗色背景样式，减少暗色首屏白闪；启动屏随后由令牌接管。

`main.ts` 在 `app.mount` 前调用 `initTheme()`。

### 5.4 生效时机

| 场景 | 行为 |
| --- | --- |
| 管理员保存默认主题 | 更新 `auth.site.default_theme`；管理员未显式选择时立即应用 |
| 普通用户在线 | 下次加载生效 |
| 用户点「跟随站点默认」 | 清除显式标记，立即应用当前站点默认，之后继续跟随 |
| 用户显式选择 | 永久优先于站点默认，直到点「跟随站点默认」 |

---

## 6. 代码编辑器

- 直接依赖：`@codemirror/language`（当前 6.13.1）与 `@lezer/highlight`（当前 1.2.5），安装前确认 npm 最新稳定版本。
- `components/codeEditorTheme.ts`：
  - `buildHighlightStyle()`：用 `HighlightStyle.define` 将标签映射到 `var(--code-*)`。
  - `buildEditorTheme(dark)`：`EditorView.theme` 覆盖背景、文字、gutter、选中、活动行、光标。
  - `resolveEditorTheme(themeId, dark)`：classic 暗色返回 `[oneDark, surfaceAlign]`，classic 亮色返回 `[surfaceAlign]`，其他主题返回 `[surfaceAlign, tokenTheme, highlightStyle]`。
- `CodeEditor.vue` 的 `themeExtension` 从只吃 `isDark` 改为吃 `themeId + isDark`，监听两者并 `reconfigure`。
- CSS 变量在 CodeMirror `style-mod` 中以值字符串注入；若 WKWebView 验证失败，回退为从主题元数据读取具体色值，颜色仍来自同一套主题定义。

---

## 7. 界面

### 7.1 导航栏

- `ThemeSwitcher.vue` 保持 v3.19.x 原样：图标按钮 + 三档下拉（亮 / 暗 / 跟随系统），**不承载主题选择**。
- 图标按 `mode` 显示 Monitor / Sunny / Moon；按钮带 `aria-label` 与 `title`。

### 7.2 个人中心外观页 / ThemePanel / ThemePreviewCard

- 新增路由 `/profile/appearance`（`profile-appearance`）与菜单项「外观」，组件 `AppearanceSection.vue`。
- `AppearanceSection` 只承载 `ThemePanel`；「基本资料」页不再包含外观设置。
- `ThemePanel`：
  - 明暗三档：原生 `<button>` 或 `el-radio-group`，带 `aria-pressed` / 可读标签。
  - 「跟随站点默认」按钮：显示当前站点默认主题名；显式选择时高亮提示。
  - 5 张 `ThemePreviewCard`。
- `ThemePreviewCard`：
  - 接收 `themeId`、`selected`、`current`。
  - 内部渲染亮 / 暗两个迷你窗口：导航条、卡片、按钮、3 行代码。
  - 预览根节点设置 `data-theme-preview="<id>"` 与按需 `.dark`，颜色全部来自令牌。
  - 卡片本身是 `<button>`，带 `aria-pressed`。
- 个人中心独立「外观」页说明「当前主题 / 明暗模式 / 是否跟随站点默认 / 偏好仅保存在本设备」。

### 7.3 后台

- `SETTINGS_TABS = ['basic', 'appearance', 'security', 'ranklist', 'avatar', 'passkey', 'storage']`。
- `SiteAppearanceTab.vue`：5 张卡片 + 当前默认标记 + 保存按钮；不做启用 / 禁用与排序。
- `SettingsForm` 增加 `default_theme: ThemeId`；`GROUP_FIELDS.appearance = ['default_theme']`；`saveGroup('appearance')` 发送 `{ default_theme }`。
- 保存成功后：`applyGroup` 回写表单与基线，更新 `auth.site.default_theme`，未显式选择的管理员立即应用。
- 保留脏标记、`?tab=appearance` 深链、离开确认。

---

## 8. 后端契约与迁移

### 8.1 迁移

`backend/migrations/0020_default_theme.sql`：

```sql
INSERT INTO settings (key, value)
VALUES ('site.default_theme', '"classic"')
ON CONFLICT (key) DO NOTHING;
```

### 8.2 模型与读写

- `SiteSettings` 增加 `#[serde(default)] pub default_theme: ThemeId`，`Default` 为 `Classic`。
- `get_site_settings` 读取 `site.default_theme`，`ThemeId::parse` 失败时回退 `Classic`。
- `update_site_settings` 增加 `default_theme: Option<ThemeId>` 参数（保留 `#[allow(clippy::too_many_arguments)]`），写入 `site.default_theme`。
- `UpdateSiteSettingsRequest` 增加 `default_theme: Option<ThemeId>`。
- `AdminSiteSettings` 增加 `default_theme: ThemeId`，`from_site_and_state` 透传。
- `admin_update_settings` 调用 `update_site_settings` 时传入 `req.default_theme`。

### 8.3 API 语义

| 接口 | 说明 |
| --- | --- |
| `GET /api/v1/site` | 公开只读，返回 `default_theme` |
| `PATCH /api/v1/admin/settings` | 仅 Admin + CSRF，接受 `default_theme` |
| 非法主题值 | 反序列化失败 4xx |
| 数据库未知值 | 读取回退 `classic` |
| 旧客户端 | 忽略新字段；新前端缺字段时使用 `classic` |

- OpenAPI：注册 `ThemeId` schema 与新增字段，运行 `./scripts/export-openapi.sh`；禁止手改 `schema.d.ts`。
- 审计：`PATCH /api/v1/admin/settings` 已被现有管理端审计中间件覆盖，不新增表；确认 `audit/registry.rs` 动作规格。
- 权限：沿用 `require_admin` + `verify_csrf`，不新增公开写接口。

---

## 9. 测试设计

### 后端

- `domain`：`ThemeId` 的 `parse` / `as_str` / `Default` / 未知值单元测试。
- `db_integration`：站点默认主题读写与回退；更新调用签名。
- `api_integration`：
  - Admin PATCH `default_theme` 后 `GET /site` 返回新值；
  - 非 Admin 被拒；
  - 非法值被拒；
  - 原有站点设置测试补参数。

### 前端

- `tests/theme.test.ts`：
  - 显式主题读写、跟随站点默认、非法缓存回退；
  - 站点默认应用与显式选择保护；
  - meta theme-color、`data-theme`、`dark` 同步；
  - 首屏脚本关键逻辑可抽为纯函数（若内联脚本保持最小化，则以 Store 行为覆盖）。
- `tests/home-and-chrome.test.ts`：ThemeSwitcher 保持原三档下拉，断言 3 个菜单项。
- `tests/admin-settings.test.ts`：页签 6 → 7、外观页签 payload、默认标记、保存后应用。
- `tests/constants-and-i18n.test.ts`：`THEME_IDS` 与元数据完整性、双语键。

---

## 10. 风险与权衡

| 风险 | 说明 | 处理 |
| --- | --- | --- |
| 10 套令牌 + 5 套色阶维护量大 | 后续改色易漂移 | 主题只覆盖差异项；色阶脚本生成；建立验收清单 |
| 经典主题像素级回归 | 选择器或顺序错误会全站变色 | classic 不新增覆盖；严格 `:not(.dark)`；人工截图比对 |
| Element Plus 蓝色残留 | 静态色阶未覆盖 | 每主题覆盖 primary 色阶；逐组件检查 |
| 首屏闪烁 | 首次访问或改默认后短暂旧主题 | 本地缓存 + 中性启动屏；写入验收说明 |
| 桌面 WebView 较老 | 新 CSS 特性不可用 | 不用 `color-mix()`；显式色阶 |
| 桌面端打包前端 | Web 发布后客户端仍旧主题 | 同步重建桌面端；发布说明注明 |
| Solarized / Nord 对比度低 | 读题困难 | 保留底色与点缀，正文 / 边框提对比；人工对比度检查 |
| 极客全直角影响可点击性 | 按钮 / 标签辨识度下降 | 保留焦点环、hover 背景与语义色 |
| 编辑器 CSS 变量兼容性 | 语法色不生效 | 先验证；必要时回退 JS 具体色值 |
| 用户选过后无法回默认 | 管理员默认失效 | 「跟随站点默认」清除显式标记 |
| style:check 拦截主题文件 | CI 失败 | 主题文件按令牌定义文件处理；README 同步 |
| i18n 键缺失 / 页签断言过期 | 页面显示键名 / 单测失败 | 新增 appearance 命名空间；同步更新测试 |
