<script setup lang="ts">
import { onMounted, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage, ElMessageBox } from 'element-plus'
import { Check, EditPen, Refresh, Search, Coin } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type AdminAdjustMode,
  type AdminPointLedgerItem,
  type AdminUserItem,
  type PointReason,
  type PointsConfig,
} from '@/api/client'
import { formatDateTime } from '@/i18n/datetime'

const { t } = useI18n()

const activeTab = ref<'config' | 'ledger'>('config')

// Config state
const configLoading = ref(false)
const savingConfig = ref(false)
const backfilling = ref(false)
const cfg = reactive<PointsConfig>({
  enabled: true,
  first_ac_unrated: 2,
  first_ac_intro: 2,
  first_ac_easy: 5,
  first_ac_medium: 10,
  first_ac_hard: 20,
  daily_first_ac_bonus: 5,
  daily_practice_cap: 60,
  contest_participation_bonus: 15,
  contest_gold_bonus: 50,
  contest_silver_bonus: 30,
  contest_bronze_bonus: 15,
  email_verified_bonus: 1,
  comment_min_lifetime_points: 10,
  solution_min_lifetime_points: 50,
  bounty_min_lifetime_points: 100,
})

// Ledger state
const ledgerLoading = ref(false)
const ledgerItems = ref<AdminPointLedgerItem[]>([])
const ledgerTotal = ref(0)
const ledgerPage = ref(1)
const ledgerPageSize = ref(20)
const ledgerQ = ref('')
const ledgerReason = ref<PointReason | ''>('')

const reasonOptions: PointReason[] = [
  'problem_first_ac',
  'daily_first_ac',
  'contest_participation',
  'contest_medal',
  'email_verified',
  'historical_backfill',
  'admin_grant',
  'admin_spend',
  'admin_penalty',
  'plagiarism_clawback',
  'contest_dq_clawback',
  'solution_tip_sent',
  'solution_tip_received',
]

// Manual adjust dialog state
const adjustVisible = ref(false)
const adjusting = ref(false)
const searchingUsers = ref(false)
const userOptions = ref<AdminUserItem[]>([])
const adjustForm = reactive<{
  user_id: number | null
  mode: AdminAdjustMode
  amount: number
  note: string
}>({
  user_id: null,
  mode: 'grant',
  amount: 10,
  note: '',
})

async function fetchConfig() {
  configLoading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/admin/points/config')
    if (error) {
      ElMessage.error(extractApiError(error, 'common.hints.loadFailed'))
      return
    }
    if (data) Object.assign(cfg, data)
  } finally {
    configLoading.value = false
  }
}

async function handleSaveConfig() {
  savingConfig.value = true
  try {
    const { data, error } = await api.PATCH('/api/v1/admin/points/config', {
      body: { ...cfg },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.saveFailed'))
    if (data) Object.assign(cfg, data)
    ElMessage.success(t('adminPoints.messages.configSaved'))
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    savingConfig.value = false
  }
}

async function handleBackfill() {
  try {
    await ElMessageBox.confirm(
      t('adminPoints.backfill.confirmMessage'),
      t('adminPoints.backfill.confirmTitle'),
      { type: 'warning' },
    )
    backfilling.value = true
    const { data, error } = await api.POST('/api/v1/admin/points/backfill')
    if (error || !data) throw new Error(extractApiError(error, 'adminPoints.backfill.failed'))
    ElMessage.success(
      t('adminPoints.backfill.success', {
        users: data.affected_users,
        entries: data.awarded_entries,
        points: data.total_points_granted,
      }),
    )
    if (activeTab.value === 'ledger') await fetchLedger()
  } catch (e: unknown) {
    if (e !== 'cancel') {
      ElMessage.error(e instanceof Error ? e.message : t('adminPoints.backfill.failed'))
    }
  } finally {
    backfilling.value = false
  }
}

async function fetchLedger() {
  ledgerLoading.value = true
  try {
    const { data, error } = await api.GET('/api/v1/admin/points/ledger', {
      params: {
        query: {
          q: ledgerQ.value.trim() || undefined,
          reason: ledgerReason.value || undefined,
          page: ledgerPage.value,
          page_size: ledgerPageSize.value,
        },
      },
    })
    if (error) {
      ElMessage.error(extractApiError(error, 'common.hints.loadFailed'))
      return
    }
    if (data) {
      ledgerItems.value = data.items
      ledgerTotal.value = data.total
    }
  } finally {
    ledgerLoading.value = false
  }
}

function handleLedgerFilter() {
  if (ledgerPage.value === 1) {
    fetchLedger()
  } else {
    ledgerPage.value = 1
  }
}

async function searchUsers(q: string) {
  searchingUsers.value = true
  try {
    const { data } = await api.GET('/api/v1/admin/users', {
      params: { query: { q: q.trim() || undefined, page: 1, page_size: 20 } },
    })
    userOptions.value = data?.items ?? []
  } finally {
    searchingUsers.value = false
  }
}

function openAdjustDialog() {
  adjustForm.user_id = null
  adjustForm.mode = 'grant'
  adjustForm.amount = 10
  adjustForm.note = ''
  adjustVisible.value = true
  searchUsers('')
}

async function handleAdjustSubmit() {
  if (!adjustForm.user_id) {
    ElMessage.warning(t('adminPoints.adjust.selectUserHint'))
    return
  }
  if (!adjustForm.note.trim()) {
    ElMessage.warning(t('adminPoints.adjust.noteRequired'))
    return
  }
  adjusting.value = true
  try {
    const { error } = await api.POST('/api/v1/admin/points/adjust', {
      body: {
        user_id: adjustForm.user_id,
        mode: adjustForm.mode,
        amount: Math.max(1, Math.round(adjustForm.amount)),
        note: adjustForm.note.trim(),
      },
    })
    if (error) throw new Error(extractApiError(error, 'common.hints.saveFailed'))
    ElMessage.success(t('adminPoints.adjust.success'))
    adjustVisible.value = false
    await fetchLedger()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    adjusting.value = false
  }
}

function reasonTagType(reason: PointReason): 'success' | 'warning' | 'danger' | 'info' | 'primary' {
  switch (reason) {
    case 'problem_first_ac':
    case 'daily_first_ac':
    case 'email_verified':
    case 'historical_backfill':
    case 'solution_tip_received':
      return 'success'
    case 'contest_participation':
    case 'contest_medal':
      return 'warning'
    case 'admin_grant':
      return 'primary'
    case 'admin_spend':
    case 'solution_tip_sent':
      return 'info'
    case 'admin_penalty':
    case 'plagiarism_clawback':
    case 'contest_dq_clawback':
      return 'danger'
  }
}

function formatDelta(val: number): string {
  if (val > 0) return `+${val}`
  return String(val)
}

watch(ledgerPage, fetchLedger)
watch(ledgerReason, handleLedgerFilter)
watch(activeTab, (tab) => {
  if (tab === 'ledger' && ledgerItems.value.length === 0) {
    fetchLedger()
  }
})

onMounted(fetchConfig)
</script>

<template>
  <div>
    <div class="top-bar">
      <div>
        <h1 class="title">{{ t('adminPoints.title') }}</h1>
        <p class="sub">{{ t('adminPoints.subtitle') }}</p>
      </div>
    </div>

    <div class="surface-card board-card">
      <el-tabs v-model="activeTab">
        <el-tab-pane :label="t('adminPoints.tabs.config')" name="config">
          <div v-loading="configLoading" class="config-wrap">
            <div class="enable-banner">
              <div>
                <div class="enable-title">{{ t('adminPoints.fields.enabled') }}</div>
                <div class="enable-hint">{{ t('adminPoints.fields.enabledHint') }}</div>
              </div>
              <el-switch v-model="cfg.enabled" />
            </div>

            <div class="section-block">
              <h3>{{ t('adminPoints.sections.practice') }}</h3>
              <div class="grid-3">
                <el-form-item :label="t('adminPoints.fields.firstAcUnrated')">
                  <el-input-number v-model="cfg.first_ac_unrated" :min="0" :max="10000" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminPoints.fields.firstAcIntro')">
                  <el-input-number v-model="cfg.first_ac_intro" :min="0" :max="10000" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminPoints.fields.firstAcEasy')">
                  <el-input-number v-model="cfg.first_ac_easy" :min="0" :max="10000" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminPoints.fields.firstAcMedium')">
                  <el-input-number v-model="cfg.first_ac_medium" :min="0" :max="10000" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminPoints.fields.firstAcHard')">
                  <el-input-number v-model="cfg.first_ac_hard" :min="0" :max="10000" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminPoints.fields.dailyFirstAcBonus')">
                  <el-input-number v-model="cfg.daily_first_ac_bonus" :min="0" :max="10000" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminPoints.fields.dailyPracticeCap')">
                  <el-input-number v-model="cfg.daily_practice_cap" :min="0" :max="100000" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminPoints.fields.emailVerifiedBonus')">
                  <el-input-number v-model="cfg.email_verified_bonus" :min="0" :max="1000" class="w-full" />
                </el-form-item>
              </div>
            </div>

            <div class="section-block">
              <h3>{{ t('adminPoints.sections.contest') }}</h3>
              <div class="grid-4">
                <el-form-item :label="t('adminPoints.fields.contestParticipationBonus')">
                  <el-input-number v-model="cfg.contest_participation_bonus" :min="0" :max="10000" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminPoints.fields.contestGoldBonus')">
                  <el-input-number v-model="cfg.contest_gold_bonus" :min="0" :max="10000" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminPoints.fields.contestSilverBonus')">
                  <el-input-number v-model="cfg.contest_silver_bonus" :min="0" :max="10000" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminPoints.fields.contestBronzeBonus')">
                  <el-input-number v-model="cfg.contest_bronze_bonus" :min="0" :max="10000" class="w-full" />
                </el-form-item>
              </div>
            </div>

            <div class="section-block">
              <h3>{{ t('adminPoints.sections.community') }}</h3>
              <div class="grid-3">
                <el-form-item :label="t('adminPoints.fields.commentMinPoints')">
                  <el-input-number v-model="cfg.comment_min_lifetime_points" :min="0" :max="100000" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminPoints.fields.solutionMinPoints')">
                  <el-input-number v-model="cfg.solution_min_lifetime_points" :min="0" :max="100000" class="w-full" />
                </el-form-item>
                <el-form-item :label="t('adminPoints.fields.bountyMinPoints')">
                  <el-input-number v-model="cfg.bounty_min_lifetime_points" :min="0" :max="100000" class="w-full" />
                </el-form-item>
              </div>
            </div>

            <div class="actions-bar">
              <el-button type="primary" :icon="Check" :loading="savingConfig" @click="handleSaveConfig">
                {{ t('common.actions.saveChanges') }}
              </el-button>
            </div>

            <div class="backfill-card">
              <div>
                <h4>{{ t('adminPoints.sections.backfill') }}</h4>
                <p>{{ t('adminPoints.backfill.desc') }}</p>
              </div>
              <el-button type="warning" plain :icon="Coin" :loading="backfilling" @click="handleBackfill">
                {{ t('adminPoints.backfill.button') }}
              </el-button>
            </div>
          </div>
        </el-tab-pane>

        <el-tab-pane :label="t('adminPoints.tabs.ledger')" name="ledger">
          <div class="filter-bar">
            <div class="filter-left">
              <el-input
                v-model="ledgerQ"
                size="small"
                clearable
                :prefix-icon="Search"
                :placeholder="t('adminPoints.ledger.searchPlaceholder')"
                style="width: 240px"
                @keyup.enter="handleLedgerFilter"
                @clear="handleLedgerFilter"
              />
              <el-select
                v-model="ledgerReason"
                size="small"
                clearable
                :placeholder="t('adminPoints.ledger.allReasons')"
                style="width: 200px"
              >
                <el-option
                  v-for="r in reasonOptions"
                  :key="r"
                  :label="t(`points.reasons.${r}`)"
                  :value="r"
                />
              </el-select>
              <el-button size="small" :icon="Refresh" @click="fetchLedger">
                {{ t('common.actions.refresh') }}
              </el-button>
            </div>
            <el-button type="primary" size="small" :icon="EditPen" @click="openAdjustDialog">
              {{ t('adminPoints.ledger.adjustButton') }}
            </el-button>
          </div>

          <div class="scroll-x">
          <el-table v-loading="ledgerLoading" :data="ledgerItems" class="w-full" size="small">
              <el-table-column :label="t('common.fields.user')" min-width="170">
                <template #default="{ row }">
                  <router-link :to="`/users/${row.user_id}`" class="user-link">{{ row.nickname }}</router-link>
                  <span class="sub-id">@{{ row.username }}</span>
                </template>
              </el-table-column>
              <el-table-column :label="t('points.columns.reason')" width="150">
                <template #default="{ row }">
                  <el-tag size="small" :type="reasonTagType(row.reason)" effect="plain">
                    {{ t(`points.reasons.${row.reason}`) }}
                  </el-tag>
                </template>
              </el-table-column>
              <el-table-column :label="t('points.columns.deltaBalance')" width="100" align="right">
                <template #default="{ row }">
                  <span :class="['mono tabular-nums delta', row.delta_balance > 0 ? 'pos' : row.delta_balance < 0 ? 'neg' : '']">
                    {{ formatDelta(row.delta_balance) }}
                  </span>
                </template>
              </el-table-column>
              <el-table-column :label="t('points.columns.deltaLifetime')" width="100" align="right">
                <template #default="{ row }">
                  <span :class="['mono tabular-nums delta', row.delta_lifetime > 0 ? 'pos' : row.delta_lifetime < 0 ? 'neg' : '']">
                    {{ formatDelta(row.delta_lifetime) }}
                  </span>
                </template>
              </el-table-column>
              <el-table-column :label="t('points.columns.balanceAfter')" width="100" align="right">
                <template #default="{ row }">
                  <span class="mono tabular-nums">{{ row.balance_after }}</span>
                </template>
              </el-table-column>
              <el-table-column :label="t('points.columns.reference')" width="110">
                <template #default="{ row }">
                  <router-link
                    v-if="row.ref_type === 'problem' && row.ref_id"
                    :to="`/problems/${row.ref_id}`"
                    class="ref-link mono"
                  >
                    P{{ row.ref_id }}
                  </router-link>
                  <router-link
                    v-else-if="row.ref_type === 'contest' && row.ref_id"
                    :to="`/contests/${row.ref_id}`"
                    class="ref-link mono"
                  >
                    C{{ row.ref_id }}
                  </router-link>
                  <span v-else class="sub-id">-</span>
                </template>
              </el-table-column>
              <el-table-column :label="t('adminPoints.ledger.operator')" width="120">
                <template #default="{ row }">
                  <span v-if="row.operator_username" class="sub-id">@{{ row.operator_username }}</span>
                  <span v-else class="sub-id">-</span>
                </template>
              </el-table-column>
              <el-table-column prop="note" :label="t('points.columns.note')" min-width="200" show-overflow-tooltip />
              <el-table-column :label="t('common.fields.time')" width="160">
                <template #default="{ row }">
                  <span class="tabular-nums text-xs">{{ formatDateTime(row.created_at) }}</span>
                </template>
              </el-table-column>
            </el-table>
          </div>

          <div class="pager">
            <el-pagination
              v-model:current-page="ledgerPage"
              :page-size="ledgerPageSize"
              :total="ledgerTotal"
              layout="total, prev, pager, next"
              background
            />
          </div>
        </el-tab-pane>
      </el-tabs>
    </div>

    <el-dialog v-model="adjustVisible" :title="t('adminPoints.adjust.title')" width="520px">
      <el-form label-position="top">
        <el-form-item :label="t('adminPoints.adjust.user')">
          <el-select
            v-model="adjustForm.user_id"
            filterable
            remote
            clearable
            :remote-method="searchUsers"
            :loading="searchingUsers"
            :placeholder="t('adminPoints.adjust.searchUser')" class="w-full"
          >
            <el-option
              v-for="u in userOptions"
              :key="u.id"
              :label="`${u.nickname} (@${u.username})`"
              :value="u.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('adminPoints.adjust.mode')">
          <el-radio-group v-model="adjustForm.mode" class="mode-group">
            <el-radio value="grant">{{ t('adminPoints.adjust.modes.grant') }}</el-radio>
            <el-radio value="spend">{{ t('adminPoints.adjust.modes.spend') }}</el-radio>
            <el-radio value="penalty">{{ t('adminPoints.adjust.modes.penalty') }}</el-radio>
          </el-radio-group>
        </el-form-item>
        <el-form-item :label="t('adminPoints.adjust.amount')">
          <el-input-number v-model="adjustForm.amount" :min="1" :max="100000" style="width: 180px" />
        </el-form-item>
        <el-form-item :label="t('adminPoints.adjust.note')">
          <el-input
            v-model="adjustForm.note"
            type="textarea"
            :rows="3"
            :placeholder="t('adminPoints.adjust.notePlaceholder')"
          />
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="adjustVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="adjusting" @click="handleAdjustSubmit">
          {{ t('common.actions.confirm') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.top-bar { display: flex; justify-content: space-between; align-items: flex-end; margin-bottom: 18px; }
.title { margin: 0; font-size: var(--fs-2xl); font-weight: 700; }
.sub { margin: 4px 0 0; font-size: var(--fs-sm); color: var(--text-secondary); }
.board-card { padding: 14px 20px 20px; }
.config-wrap { display: flex; flex-direction: column; gap: 18px; }
.enable-banner {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 16px;
  padding: 14px 16px;
  border-radius: var(--radius-md);
  background: var(--bg-subtle);
  border: 1px solid var(--border-default);
}
.enable-title { font-size: var(--fs-base); font-weight: 700; }
.enable-hint { font-size: var(--fs-xs); color: var(--text-secondary); margin-top: 3px; }
.section-block {
  padding: 14px 16px;
  border-radius: var(--radius-md);
  border: 1px solid var(--border-default);
}
.section-block h3 {
  margin: 0 0 12px;
  font-size: var(--fs-base);
  font-weight: 700;
}
.grid-3 { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 10px 16px; }
.grid-4 { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 10px 16px; }
.actions-bar { display: flex; justify-content: flex-start; }
.backfill-card {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 16px;
  flex-wrap: wrap;
  padding: 14px 16px;
  border-radius: var(--radius-md);
  background: var(--points-coin-bg);
  border: 1px solid var(--border-default);
}
.backfill-card h4 { margin: 0; font-size: var(--fs-base); font-weight: 700; }
.backfill-card p { margin: 4px 0 0; font-size: var(--fs-xs); color: var(--text-secondary); max-width: 680px; }
.filter-bar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
  margin-bottom: 14px;
}
.filter-left { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
.user-link, .ref-link { color: var(--brand-primary); text-decoration: none; font-weight: 600; }
.sub-id { margin-left: 5px; font-size: var(--fs-xs); color: var(--text-secondary); }
.delta { font-weight: 700; }
.delta.pos { color: var(--verdict-ac); }
.delta.neg { color: var(--verdict-wa); }
.pager { padding-top: 14px; display: flex; justify-content: flex-end; }
.mode-group { display: flex; flex-direction: column; align-items: flex-start; gap: 8px; }
@media (max-width: 1023.98px) {
  .grid-3, .grid-4 { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}
</style>
