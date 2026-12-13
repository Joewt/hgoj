# HGOJ v3.19.1 技术设计：站点设置分区化与分组保存

> **版本**：`v3.19.1`（PATCH，纯前端交互重构） ｜ **日期**：2026-12-13
> **需求**：[PRD](PRD.md) ｜ **实施清单**：[TASKS](TASKS.md) ｜ **发布说明**：[RELEASE_NOTES](RELEASE_NOTES.md)

---

## 1. 设计总览

- 后端 `PATCH /api/v1/admin/settings` 的所有字段均为 `Option`，`hgoj_db::settings::update_site_settings` 对 `None` 保持原值，已具备局部更新语义，**无需改后端**。
- 前端把「状态」与「展示」分离：`AdminSettingsView.vue` 独占全部表单状态、基线快照、只读运行状态与保存逻辑；5 个页签子组件只负责绑定字段、展示说明与触发 `save`。
- 存储页签复用现有 `AdminStoragePanel`，新增 `embedded` 形态消除重复标题与外框。

```text
AdminSettingsView.vue (state + baseline + save + ?tab= + leave guard)
├── el-tabs
│   ├── SiteBasicTab            name
│   ├── SiteSecurityTab         registration_enabled / captcha_provider / email_verification_required
│   ├── SiteRanklistTab         ranklist_exclude_staff
│   ├── SiteAvatarTab           avatar_provider
│   ├── SitePasskeyTab          passkey_enabled + 运行环境只读
│   └── AdminStoragePanel       embedded（自身状态与保存）
```

## 2. 状态模型

```ts
interface SettingsForm {
  name: string
  registration_enabled: boolean
  captcha_provider: CaptchaProvider
  email_verification_required: boolean
  ranklist_exclude_staff: boolean
  avatar_provider: AvatarProvider
  passkey_enabled: boolean
}

const form = reactive<SettingsForm>(defaultForm())
const baseline = reactive<SettingsForm>(defaultForm())
```

- 加载成功后 `applySettings(data)` 写入 `form`，随后 `snapshotBaseline()` 复制基线。
- 只读状态独立存放：`turnstile_configured`、`turnstile_site_key`、`mail_configured`、`passkey_configured`、`passkey_active`、`passkey_rp_id`、`passkey_rp_origins`。
- 分组字段映射：

```ts
const GROUP_FIELDS = {
  basic: ['name'],
  security: ['registration_enabled', 'captcha_provider', 'email_verification_required'],
  ranklist: ['ranklist_exclude_staff'],
  avatar: ['avatar_provider'],
  passkey: ['passkey_enabled'],
}
```

## 3. 局部保存内核

```ts
async function saveGroup(group: SettingsGroup) {
  if (group === 'basic' && !form.name.trim()) {
    ElMessage.warning(t('adminSettings.nameRequired'))
    return
  }
  if (group === 'passkey' && !passkeyConfigured.value) return

  saving[group] = true
  try {
    const body = buildPayload(group) // 见下表，字段严格限定在本组
    const { data, error } = await api.PATCH('/api/v1/admin/settings', { body })
    if (error || !data) throw new Error(extractApiError(error, 'common.hints.saveFailed'))
    applyGroup(data, group) // 只回写本组 form + baseline，并刷新只读状态
    if (group === 'basic') await auth.fetchMe()
    ElMessage.success(t('adminSettings.saved'))
  } catch (e) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    saving[group] = false
  }
}
```

| 组 | payload |
| --- | --- |
| basic | `{ name: form.name.trim() }` |
| security | `{ registration_enabled, captcha_provider, email_verification_required }` |
| ranklist | `{ ranklist_exclude_staff }` |
| avatar | `{ avatar_provider }` |
| passkey | `{ passkey_enabled }`（`passkey_configured=false` 时直接返回，不发请求） |

- **只回写本组**：`applyGroup` 仅复制该组字段到 `form` 与 `baseline`，其他页签未保存编辑不受响应影响。
- 后端会裁剪名称首尾空格；前端发送 `trim()` 后的名称并用响应体回填，避免基线漂移。
- 基础信息保存后 `auth.fetchMe()` 刷新全站品牌名与文档标题。

## 4. 脏标记与离开确认

```ts
function isDirty(group) {
  return GROUP_FIELDS[group].some((key) => form[key] !== baseline[key])
}
const storageDirty = ref(false) // 由 AdminStoragePanel 的 dirty-change 上报
const hasDirty = computed(() => GROUPS.some((group) => isDirty(group)) || storageDirty.value)
```

- 页签 `#label` 插槽渲染标题 + `<span class="dirty-dot" role="img" :aria-label="t('adminSettings.unsavedDot')" />`；「存储与资源」页签同样参与。
- 存储面板在 `apply()` 时记录 `baseline` 快照，`dirty` 计算属性逐项比较；新填写的 Access/Secret Key 无法回读比对，只要非空即视为脏。
- 圆点使用 `--brand-primary` 与 `--space-1`，不使用裸色值。
- 离开保护：

```ts
onBeforeRouteLeave(async () => {
  if (!hasDirty.value) return true
  try {
    await ElMessageBox.confirm(
      t('adminSettings.leaveConfirmMessage'),
      t('adminSettings.leaveConfirmTitle'),
      { confirmButtonText: t('adminSettings.leaveConfirmLeave'),
        cancelButtonText: t('adminSettings.leaveConfirmStay'), type: 'warning' },
    )
    return true
  } catch {
    return false
  }
})
```

- 不拦截浏览器刷新/关闭（`beforeunload` 不在范围）。

## 5. `?tab=` 深链

```ts
const SETTINGS_TABS = ['basic', 'security', 'ranklist', 'avatar', 'passkey', 'storage'] as const
const activeTab = ref(normalizeTab(route.query.tab))

watch(() => route.query.tab, (value) => {
  const next = normalizeTab(value)
  if (next !== activeTab.value) activeTab.value = next
})

watch(activeTab, (tab) => {
  if (normalizeTab(route.query.tab) === tab) return
  const query = { ...route.query }
  if (tab === 'basic') delete query.tab
  else query.tab = tab
  void router.replace({ query })
})
```

- 非法值回退 `basic`；`basic` 不写 `tab`，保持 `/admin/settings` 干净。
- 使用 `replace` 而非 `push`，避免页签切换污染历史栈；浏览器前进/后退仍通过 query 监听同步。

## 6. 页签子组件契约

| 组件 | 入参 | 事件 |
| --- | --- | --- |
| `SiteBasicTab` | `v-model:name`、`saving` | `save` |
| `SiteSecurityTab` | `v-model:registration-enabled`、`v-model:captcha-provider`、`v-model:email-verification-required`、`turnstile-configured`、`turnstile-site-key`、`mail-configured`、`saving` | `save` |
| `SiteRanklistTab` | `v-model:ranklist-exclude-staff`、`saving` | `save` |
| `SiteAvatarTab` | `v-model:avatar-provider`、`saving` | `save` |
| `SitePasskeyTab` | `v-model:passkey-enabled`、`passkey-configured`、`passkey-active`、`passkey-rp-id`、`passkey-rp-origins`、`saving` | `save` |

- 子组件只负责展示与输入，不直接调用 API，便于测试断言父组件 payload。

## 7. 存储面板嵌入

- `AdminStoragePanel` 增加 `withDefaults(defineProps<{ embedded?: boolean }>(), { embedded: false })`。
- `embedded=true` 时：
  - 根节点不再带 `surface-card`，`padding`/`margin` 归零，去除边框与背景；
  - 隐藏 `.panel-head`（标题、副标题），保留右上角「主密钥已配置/缺失」标签；
  - 表单、操作栏、用量、迁移任务表与轮询逻辑不变。
- 页签使用 `lazy`，首次打开「存储与资源」才挂载并请求 `GET /api/v1/admin/storage`。

## 8. 只读状态补显

| 页签 | 状态 | 展示 |
| --- | --- | --- |
| 注册与安全 | `turnstile_configured` | 已配置：success tag + site key（`mono`）；未配置：现有 warning/info alert |
| 注册与安全 | `mail_configured` | 否：warning alert；是：success tag |
| 通行密钥 | `passkey_configured` | 已配置/未配置 tag + RP ID / Origins 表 |
| 通行密钥 | `passkey_active` | 「运行中 / 未生效」tag |

## 9. i18n 与样式

新增键（zh-CN / en-US 同名同构）：

- `adminSettings.tabs.{basic,security,ranklist,avatar,passkey,storage}`
- `adminSettings.sections.{basic,security,ranklist,avatar,passkey}`
- `adminSettings.status.{active,inactive,turnstileConfigured,turnstileSiteKey,mailConfigured}`
- `adminSettings.unsavedDot`
- `adminSettings.leaveConfirmTitle` / `leaveConfirmMessage` / `leaveConfirmLeave` / `leaveConfirmStay`
- `adminSettings.nameRequired`

- 现有 `adminSettings.fields.*`、`captchaModes.*`、`avatarModes.*`、通行密钥与 storage 文案全部保留复用。
- 移除旧 `<el-input style="max-width: 320px">`，改为 scoped `.name-input`；圆点、状态框、说明文字全部使用令牌。
- `frontend/tests/` 放置测试，避免 `style:check` / `i18n:check` 扫描。

## 10. 测试设计（`frontend/tests/admin-settings.test.ts`）

1. 6 个页签按序渲染。
2. 基础信息只发 `{ name }`；空名拦截且无请求。
3. 注册与安全只发三字段，不含 `captcha_enabled`。
4. 排行榜 / 头像 / 通行密钥 payload 精确匹配；未配置通行密钥时不发请求。
5. 改动后对应页签出现圆点，保存成功后消失。
6. `?tab=storage` 直达、切换写回 query、`basic` 移除 `tab`、历史 query 同步。
7. 有脏改动离开触发确认，取消阻断、确认放行；无脏改动不弹窗。
8. `embedded` 为真时不渲染 `.panel-head`，独立渲染时保留。

挂载使用真实 memory router + `<router-view />` 根组件，确保 `onBeforeRouteLeave` 注册生效。

## 11. 风险与权衡

| 风险 | 说明 | 处理 |
| --- | --- | --- |
| 审计条数增加 | 每次保存各记录一条 `settings_update` | 接受，发布说明注明，不改后端 |
| 单字段页签偏空 | 排行榜/头像页签内容少 | 说明文案 + 收窄表单，不加装饰 |
| 懒加载时机变化 | 存储设置首开页签才请求，迁移轮询延后 | 发布说明注明 |
| 回填覆盖编辑 | 全量响应可能覆盖其他页签 | `applyGroup` 只回写本组 |
| 通行密钥/Turnstile 硬约束 | 后端 400 兜底 | 前端保留禁用态与告警 |
| 窄屏体验 | 360px 页签拥挤 | 页签横向滚动，人工验收 |
