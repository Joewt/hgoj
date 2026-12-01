# HGOJ 前端国际化（i18n）开发约定

> 适用版本：`v3.1.1`+。本文件是前端文案抽取与新增语言的**唯一操作规范**，改造页面或新增语言前请先完整阅读。

## 1. 运行时结构

| 文件 | 职责 |
| --- | --- |
| `src/i18n/registry.ts` | 语言注册表（`SUPPORTED_LOCALES`）、默认 / 回退语言、浏览器语言匹配、`localStorage` 读写 |
| `src/i18n/index.ts` | `createI18n` 实例（Composition 模式）、`setI18nLanguage` |
| `src/i18n/title.ts` | 路由标题键记录与 `document.title` 刷新 |
| `src/i18n/datetime.ts` | `formatDateTime` / `formatDate` / `formatNumber` / `formatRelativeTime` |
| `src/stores/locale.ts` | 当前语言状态、切换、持久化、`<html lang>` 同步 |
| `src/components/LocaleSwitcher.vue` | 语言切换下拉控件 |
| `src/i18n/locales/zh-CN/*.ts` | **基准语言包**，键结构的唯一事实源 |
| `src/i18n/locales/en-US/*.ts` | 英文语言包，通过 `MessageSchema` 强制与中文键结构一致 |

## 2. 在组件中使用

```vue
<script setup lang="ts">
import { useI18n } from 'vue-i18n'

const { t } = useI18n()
</script>

<template>
  <h1>{{ t('problem.title') }}</h1>
  <el-input :placeholder="t('problem.searchPlaceholder')" />
  <el-table-column :label="t('common.fields.problem')" />
</template>
```

- **禁止**在模板、`ElMessage`、`ElMessageBox`、`placeholder`、`title`、`aria-label` 中直接写中文或英文用户可见文案。
- 脚本中的静态选项数组不要写死文案：要么只存 `value`，在模板里 `t(key)`；要么用 `computed` 包裹并调用 `t()`，保证切换语言时响应式更新。
- 动态参数使用具名插值：`t('problem.total', { count: 12 })`，语言包里写 `共 {count} 道题`。
- 语言包中的字面 `@` 必须使用字面量插值转义为 `{'@'}`（如 `"alice{'@'}example.edu"`、`"{nickname} ({'@'}{username})"`），否则 `vue-i18n` 会按 linked message 语法解析并在渲染期抛错。
- 不要在前端拼接语序（如 `t('a') + ' ' + t('b')`），需要整句就新增一个键。

## 3. 命名规范

- 键路径：`命名空间.区块.含义`，小驼峰，例如 `problem.filters.difficulty`、`admin.judges.tokenCreated`、`lists.createDialog.title`。
- 命名空间按业务域拆文件（见 `src/i18n/locales/zh-CN/index.ts`），**不要**新增超大单文件。
- 通用文案优先复用 `common`：`common.actions.*`、`common.hints.*`、`common.fields.*`、`common.verdict.*`、`common.verdictShort.*`、`common.difficulty.*`、`common.role.*`、`common.judgeStage.*`、`common.units.*`、`common.time.*`。
- 新增键必须**同时**写入 `zh-CN` 与 `en-US` 对应文件，键名与层级完全一致；`pnpm typecheck` 会强制校验。

## 4. 中文文案要求

- 抽取时**逐字保留** `v3.1.0` 现网中文，不调整措辞、标点与空格（全角括号、省略号等保持原样），确保中文体验零回归。
- 英文翻译使用 OJ 领域标准术语：`Accepted`、`Wrong Answer`、`Time Limit Exceeded`、`Submission`、`Problem Set`、`Difficulty`、`Scoreboard`、`Rejudge`、`Special Judge`。

## 5. 不允许进入语言包的内容（例外清单）

1. 判题裁决缩写：`AC` / `WA` / `TLE` / `MLE` / `RE` / `CE` / `PE` / `OLE` / `PD` / `RJ` / `IE`。
2. 单位：`ms`、`s`、`KB`、`MB`、`%`，代码模板与用户输入占位示例（如 `A`、`EOF`、代码片段）。
3. 品牌名 `HGOJ`、`HG`、外部链接名称。
4. 后端返回的题目、公告、比赛、题单、昵称等用户/管理员录入内容。
5. JS/TS 与模板注释（`//`、`/* */`、`<!-- -->`）可以使用中文。
6. `console.*` 开发日志。

## 6. 日期、数字与错误

```ts
import { formatDate, formatDateTime, formatNumber, formatRelativeTime } from '@/i18n/datetime'
```

- 所有面向用户的时间展示改用上述工具，删除零散的 `.toLocaleString()` / `.toLocaleDateString()`。
- `extractApiError(error, '某个i18n键')` 的第二个参数必须是**i18n 键**（如 `'common.hints.saveFailed'`、`'problem.submitFailed'`），不再是中文文案；错误码的本地化已在函数内部完成。

## 7. 新增语言流程

1. `cp -r src/i18n/locales/zh-CN src/i18n/locales/<code>` 并翻译所有值（保持键名不变）。
2. 在 `src/i18n/registry.ts` 的 `SUPPORTED_LOCALES` 追加 `{ code, label, short, elementLocale }`。
3. 在 `src/i18n/index.ts` 的 `messages` 中注册新语言包。
4. `pnpm typecheck`（键结构校验）→ `pnpm build` → 按验收清单巡检。

## 8. 自检命令

```bash
# 类型检查（并行开发时只关注自己负责文件的报错）
cd frontend && pnpm exec vue-tsc --noEmit

# 键覆盖率与 vue-i18n 文案编译检查（CI 门禁，防止缺失键或未转义 @ 导致渲染异常）
cd frontend && pnpm run i18n:check

# 扫描指定文件中残留的中文（人工确认均为注释或例外清单内容）
python3 -c "import re,sys
for f in sys.argv[1:]:
    for i,l in enumerate(open(f,encoding='utf-8'),1):
        if re.search(r'[\u4e00-\u9fff]', l): print(f+':'+str(i)+': '+l.rstrip())" src/views/ProblemListView.vue
```
