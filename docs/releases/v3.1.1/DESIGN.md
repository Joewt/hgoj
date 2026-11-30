# HGOJ v3.1.1 技术设计（DESIGN）— 前端国际化（i18n）底座

> **需求文档**：[`PRD.md`](PRD.md) ｜ **实施清单**：[`TASKS.md`](TASKS.md)
> **前置基线**：[`docs/v3-spec-api-rbac-ui.md`](../../v3-spec-api-rbac-ui.md) · [`v3.1.0 DESIGN`](../v3.1.0/DESIGN.md)

---

## 1. 现状评估

| 维度 | 现状 |
| --- | --- |
| 技术栈 | Vue 3.5 + Vite 7 + TypeScript 5.8 + Element Plus 2.9 + Pinia 3 |
| 文案分布 | 28 个 `.vue` 文件约 842 行含中文；`utils/difficulty.ts` 等含中文枚举标签 |
| 第三方语言 | Element Plus 默认中文，未使用 `ElConfigProvider` |
| 日期展示 | 各页面直接调用 `toLocaleString` / 手工截取，格式不统一 |
| 错误处理 | `api/client.ts::extractApiError` 直接透出后端中文 `message` |
| 路由标题 | 无动态标题机制，浏览器标题固定为站点默认 |

---

## 2. 方案选型

| 方案 | 优点 | 缺点 | 结论 |
| --- | --- | --- | --- |
| **vue-i18n 11（Composition 模式）** | Vue 官方生态、`useI18n()` 类型友好、支持插值/复数/消息编译器、与 Element Plus 生态成熟组合 | 引入约 20 KB gzip 运行时 | ✅ 采用 |
| i18next + vue-i18next | 生态大、插件多 | Vue 集成非官方、模板中 `$t` 类型提示弱 | 否 |
| 自研 `t()` + 对象查表 | 零依赖、体积极小 | 需自造插值/回退/复数/类型校验，长期维护成本高 | 否 |

**关键取舍**
1. 使用 **Legacy 模式关闭**（`legacy: false`）的 Composition API，配合 `<script setup>` 中 `const { t } = useI18n()`。
2. 语言包采用**静态对象字面量**，不使用异步加载，保证 TS 类型推导、tree-shaking 与首屏无额外请求。
3. 不引入 URL 语言前缀（本期范围外），语言状态集中于 Pinia + `localStorage`。

---

## 3. 目录结构与模块职责

```text
frontend/src/i18n/
├── index.ts                  # createI18n 实例、setI18nLanguage、导出 i18n
├── registry.ts               # 语言注册表（code/label/elementLocale/dir）
├── types.ts                  # MessageSchema 类型与键结构约束
├── datetime.ts               # formatDateTime / formatDate 等按语言格式化工具
├── locales/
│   ├── zh-CN/                # 基准语言（键结构唯一事实源）
│   │   ├── common.ts         # 通用按钮/状态/裁决/难度/角色/分页
│   │   ├── nav.ts
│   │   ├── auth.ts
│   │   ├── home.ts
│   │   ├── problem.ts
│   │   ├── problemDetail.ts
│   │   ├── lists.ts
│   │   ├── contests.ts
│   │   ├── status.ts
│   │   ├── submission.ts
│   │   ├── profile.ts
│   │   ├── admin.ts
│   │   ├── errors.ts
│   │   └── index.ts          # 汇总导出 messages
│   └── en-US/                # 结构与 zh-CN 完全一致
│       └── ...（同上）
└── README.md                 # 新增语言操作手册（也可放在 DESIGN 附录）

frontend/src/stores/locale.ts # 当前语言状态、检测、持久化、副作用（html lang / Element Plus）
```

**渲染链路**

```text
localStorage(hgoj_locale) / navigator.languages
        │  (main.ts 启动前 detectLocale)
        ▼
stores/locale.ts (locale ref + elementLocale computed)
        ├── createI18n({ locale }) ──► useI18n().t()  /  i18n.global.t()
        ├── <el-config-provider :locale> ──► Element Plus 内置文案
        └── document.documentElement.lang / document.title
```

---

## 4. 语言注册表（`registry.ts`）

```ts
import zhCn from 'element-plus/es/locale/lang/zh-cn'
import en from 'element-plus/es/locale/lang/en'
import type { Language } from 'element-plus/es/locale'

export interface LocaleMeta {
  code: string            // BCP 47，如 zh-CN
  label: string           // 自称：简体中文 / English
  short: string           // 导航简洁标识：中 / EN
  elementLocale: Language // Element Plus 语言包
}

export const SUPPORTED_LOCALES: LocaleMeta[] = [
  { code: 'zh-CN', label: '简体中文', short: '中', elementLocale: zhCn },
  { code: 'en-US', label: 'English', short: 'EN', elementLocale: en },
]

export const DEFAULT_LOCALE = 'zh-CN'
export const FALLBACK_LOCALE = 'zh-CN'
export const LOCALE_STORAGE_KEY = 'hgoj_locale'

export function isSupportedLocale(code: string): boolean { /* ... */ }
export function matchLocale(code?: string | null): string | null { /* zh* -> zh-CN, en* -> en-US */ }
```

> 新增语言只需在此数组追加一条 + 新增 `locales/<code>/` 目录，页面代码零改动。

---

## 5. 类型安全与键结构校验

**基准语言导出类型**：

```ts
// locales/zh-CN/index.ts
export const messages = { common, nav, auth, home, problem, problemDetail, lists, contests, status, submission, profile, admin, errors } as const
export type MessageSchema = typeof messages
```

**非基准语言强制同构**：

```ts
// locales/en-US/index.ts
import type { MessageSchema } from '../zh-CN'
export const messages: MessageSchema = { common, nav, /* ... */ }
```

由于 `MessageSchema` 为 `as const` 推导的字面量结构，英文语言包出现**缺键、多键、类型不一致**时 `pnpm typecheck` 直接报错，无需额外脚本。

**插值类型提示（可选增强）**：对带参数的键采用函数式消息而非纯字符串，避免参数名拼错：

```ts
export const problem = {
  totalCount: ({ count }: { count: number }) => `共 ${count} 道题`,
}
```

是否使用函数式消息由实现阶段按需决定（简单插值用字符串 `共 {count} 道题` 即可，`t()` 会自动插值）。

---

## 6. 运行期行为

### 6.1 `createI18n`

```ts
export const i18n = createI18n({
  legacy: false,
  globalInjection: true,
  locale: detectInitialLocale(),
  fallbackLocale: FALLBACK_LOCALE,
  messages: { 'zh-CN': zhCnMessages, 'en-US': enUsMessages },
  missingWarn: import.meta.env.DEV,
  fallbackWarn: import.meta.env.DEV,
})
```

### 6.2 Pinia store（`stores/locale.ts`）

```ts
export const useLocaleStore = defineStore('locale', () => {
  const locale = ref(i18n.global.locale.value)
  const supported = SUPPORTED_LOCALES
  const current = computed(() => SUPPORTED_LOCALES.find(l => l.code === locale.value) ?? SUPPORTED_LOCALES[0])
  const elementLocale = computed(() => current.value.elementLocale)
  function apply(code: string) { /* i18n.global.locale.value = code; document lang; persist */ }
  function setLocale(code: string) { apply(code) }
  function initLocale() { /* 读取 localStorage, 检测浏览器 */ }
  return { locale, current, supported, elementLocale, setLocale, initLocale }
})
```

### 6.3 应用接入

- `main.ts`：`app.use(i18n)`，并在挂载前 `useLocaleStore(pinia).initLocale()`。
- `App.vue`：用 `<el-config-provider :locale="localeStore.elementLocale">` 包裹 `<router-view />`。
- `router/index.ts`：`afterEach` 中根据路由 `meta.titleKey` 调用 `t()` 设置 `document.title`；站点名从 `auth.site.name` 获取。
- 业务组件：`const { t } = useI18n()`；模板中直接 `{{ t('nav.problems') }}`。

### 6.4 切换入口

- 新增 `components/LocaleSwitcher.vue`：`el-dropdown` + 地球图标（`@element-plus/icons-vue` 的 `Connection` 或文本 `中/EN`），点击调用 `localeStore.setLocale(code)`。
- 在 `PublicLayout.vue`、`AdminLayout.vue`、`LoginView.vue`、`RegisterView.vue` 引入。暗色主题使用现有 CSS 变量，不新增硬编码颜色。

---

## 7. 新增语言操作手册（可复制执行）

1. `cp -r src/i18n/locales/zh-CN src/i18n/locales/ja-JP` 并逐文件翻译（保持键名不变）。
2. 在 `src/i18n/registry.ts` 追加：

   ```ts
   { code: 'ja-JP', label: '日本語', short: 'JA', elementLocale: ja }, // import ja from 'element-plus/es/locale/lang/ja'
   ```
3. 在 `src/i18n/index.ts` 的 `messages` 中注册 `'ja-JP': jaJpMessages`（并在 `locales/ja-JP/index.ts` 用 `MessageSchema` 约束）。
4. `pnpm typecheck` 校验键结构；`pnpm build` 验证打包；按 PRD 验收清单抽查页面。
5. 更新 `docs/releases/v3.1.1/TASKS.md` 或新版本 PRD 的语言支持表。

---

## 8. API 错误本地化设计

### 8.1 本期（前端映射，契约不变）

```ts
// api/client.ts
export function extractApiError(err: unknown, fallbackKey = 'errors.fallback'): string {
  const { code, message } = normalize(err)
  if (code) {
    const key = `errors.codes.${code}`
    if (i18n.global.te(key)) return i18n.global.t(key)
  }
  if (message) return message
  return i18n.global.t(fallbackKey)
}
```

- `errors.codes.*` 覆盖后端全部稳定 `code`（见 PRD FR-06），未覆盖的 code 自动回退后端 `message`，保证不丢信息。
- 函数签名保持兼容：现有调用 `extractApiError(error, '登录失败')` 的第二个参数改为 i18n 键（如 `'auth.loginFailed'`），实现阶段统一替换。

### 8.2 后续（v3.2.0 预留方案，本期不实现）

1. 后端 `AppError` 扩展 `message_key` 字段（不改变 `code` 与 HTTP 状态），HTTP 层从 `Accept-Language` 选择语言目录渲染 `message`。
2. 前端 `api/client.ts` 在 `onRequest` 自动附加 `Accept-Language: <current locale>`。
3. 服务端目录以 `codes/*.ftl` 或 Rust 静态 `match` 实现，保持 `ErrorEnvelope` 结构不变。
4. 前端 `errors` 命名空间改为兜底，避免双份文案长期漂移。

---

## 9. 日期 / 数字格式化

```ts
export function formatDateTime(value?: string | number | Date | null): string {
  if (!value) return '—'
  const date = value instanceof Date ? value : new Date(value)
  if (Number.isNaN(date.getTime())) return '—'
  return new Intl.DateTimeFormat(i18n.global.locale.value, {
    year: 'numeric', month: '2-digit', day: '2-digit',
    hour: '2-digit', minute: '2-digit', second: '2-digit', hour12: false,
  }).format(date)
}
```

- 相对时间（如「3 分钟前」）本期保留现有实现，若已有组件使用则在 `common` 中登记键。
- `utils/format.ts` 若已存在则扩展而非新建重复文件。

---

## 10. 涉及文件清单

**新增**
- `frontend/src/i18n/{index.ts,registry.ts,datetime.ts}`
- `frontend/src/i18n/locales/zh-CN/*.ts`（13 个命名空间 + index）
- `frontend/src/i18n/locales/en-US/*.ts`（同构）
- `frontend/src/stores/locale.ts`
- `frontend/src/components/LocaleSwitcher.vue`

**修改**
- `frontend/package.json`（`vue-i18n` 依赖 + 版本号 3.1.1）
- `frontend/src/main.ts`、`App.vue`、`router/index.ts`、`api/client.ts`、`utils/difficulty.ts`
- `frontend/src/layouts/{PublicLayout,AdminLayout}.vue`
- `frontend/src/components/{ResultBadge,DifficultyBadge,TestcaseGrid,MarkdownView,CodeEditor,TrendChart}.vue`（按需）
- 全部 `frontend/src/views/**/*.vue`（28 个页面）
- 版本同步：`backend/Cargo.toml`、`backend/crates/api/src/openapi.rs`、`docs/openapi.json`、`frontend/src/api/schema.d.ts`
- 文档：`CHANGELOG.md`、`docs/releases/README.md`、`AGENTS.md`、`README.md`、`docs/releases/v3.1.1/RELEASE_NOTES.md`

---

## 11. 技术性文案例外清单

以下内容允许不进入语言包（需在此登记）：

1. 判题裁决缩写：`AC` / `WA` / `TLE` / `MLE` / `RE` / `CE` / `PE` / `OLE` / `PD` / `RJ` / `IE`（国际通用，中文界面同样使用缩写）。
2. 单位：`ms`、`MB`、`KB`、`%`、`s`，以及代码模板占位（`// your code here`）。
3. 站点品牌名 `HGOJ`、学校简称 `HG`、外部链接品牌名。
4. 用户/管理员录入的题目、公告、比赛、题单、昵称等内容。
5. 控制台日志与开发环境 warning（`console.*`），不面向最终用户。

---

## 12. 测试与验收策略

| 层级 | 手段 |
| --- | --- |
| 编译期 | `pnpm typecheck`（语言包键结构 + 组件 `t()` 键） |
| 构建期 | `pnpm build`（生产打包成功，无 i18n 编译错误） |
| 静态扫描 | 对 `frontend/src/{views,components,layouts}` 执行中文残留扫描，白名单仅保留例外清单 |
| 手工验收 | 中英文各走通：首页 → 题库筛选 → 题面提交 → 状态 → 提交详情 → 题单 → 比赛/榜单 → 个人中心 → 登录/注册/改密 → 管理后台各页 |
| 线上验收 | 合并 `demo` 后 GitHub Actions `Deploy Demo` 成功；`https://demo.hgoj.ac` 实测切换与关键页面文案 |

---

## 13. 风险与回滚

- **回滚**：本版本不涉及数据库与 API 契约，回滚仅需 revert 前端提交并重新部署，无数据修复成本。
- **中文回归**：抽取阶段要求中文文案与现网逐字一致；如出现措辞改动，以 `v3.1.0` 文案为准回填。
- **包体积**：若 gzip 增量超预期，可对 `en-US` 采用 Vite 动态导入按需加载（本期不启用，保持简单）。
