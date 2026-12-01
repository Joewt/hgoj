<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { Plus, StarFilled, Collection, Lock, Unlock } from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type ProblemListKind,
  type ProblemListSummary,
  type ProblemListVisibility,
} from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import PageHeader from '@/components/ui/PageHeader.vue'
import EmptyState from '@/components/ui/EmptyState.vue'
import SkeletonBlock from '@/components/ui/SkeletonBlock.vue'

const { t } = useI18n()
const router = useRouter()
const route = useRoute()
const auth = useAuthStore()

const initialTab = route.query.tab
const activeTab = ref<'official' | 'course' | 'personal'>(
  initialTab === 'course' || initialTab === 'personal' ? initialTab : 'official',
)
const loading = ref(false)
const loadedOnce = ref(false)
const loadError = ref(false)
const lists = ref<ProblemListSummary[]>([])

const createVisible = ref(false)
const saving = ref(false)
const form = reactive({
  title: '',
  description: '',
  kind: 'personal' as ProblemListKind,
  visibility: 'private' as ProblemListVisibility,
  cover_theme: 'blue',
})

const canCreate = computed(() => auth.isLoggedIn)

const allowedKinds = computed(() => {
  const arr: { value: ProblemListKind; labelKey: string }[] = [
    { value: 'personal', labelKey: 'lists.kind.personal' },
  ]
  if (auth.isTeacherOrAdmin) arr.push({ value: 'course', labelKey: 'lists.kind.course' })
  if (auth.isAdmin) arr.push({ value: 'official', labelKey: 'lists.kind.official' })
  return arr
})

async function fetchLists() {
  loading.value = true
  loadError.value = false
  try {
    if (activeTab.value === 'personal' && !auth.isLoggedIn) {
      lists.value = []
      loadedOnce.value = true
      return
    }
    const { data, error } = await api.GET('/api/v1/problem-lists', {
      params: {
        query: {
          kind: activeTab.value,
          mine: activeTab.value === 'personal' ? true : undefined,
        },
      },
    })
    if (error || !data) {
      loadError.value = true
      return
    }
    lists.value = data
    loadedOnce.value = true
  } catch {
    loadError.value = true
  } finally {
    loading.value = false
  }
}

function openCreate() {
  form.title = ''
  form.description = ''
  form.kind =
    activeTab.value === 'official' && auth.isAdmin
      ? 'official'
      : activeTab.value === 'course' && auth.isTeacherOrAdmin
        ? 'course'
        : 'personal'
  form.visibility = form.kind === 'personal' ? 'private' : 'public'
  form.cover_theme = 'blue'
  createVisible.value = true
}

async function handleCreate() {
  if (!form.title.trim()) {
    ElMessage.warning(t('lists.form.titleRequired'))
    return
  }
  saving.value = true
  try {
    const { data, error } = await api.POST('/api/v1/problem-lists', {
      body: {
        title: form.title.trim(),
        description: form.description.trim(),
        kind: form.kind,
        visibility: form.visibility,
        cover_theme: form.cover_theme,
        is_featured: form.kind === 'official',
      },
    })
    if (error || !data) throw new Error(extractApiError(error, 'lists.hints.createFailed'))
    ElMessage.success(t('lists.hints.createSuccess'))
    createVisible.value = false
    router.push(`/lists/${data.id}`)
  } catch (err: unknown) {
    ElMessage.error(err instanceof Error ? err.message : t('lists.hints.createFailed'))
  } finally {
    saving.value = false
  }
}

watch(activeTab, fetchLists)
watch(() => auth.isLoggedIn, fetchLists)
onMounted(fetchLists)
</script>

<template>
  <div class="page-container">
    <PageHeader :title="t('lists.title')" :subtitle="t('lists.subtitle')">
      <template v-if="canCreate" #actions>
        <el-button type="primary" :icon="Plus" @click="openCreate">
          {{ t('lists.create') }}
        </el-button>
      </template>
    </PageHeader>

    <div class="tabs-bar">
      <button
        class="tab-pill"
        :class="{ active: activeTab === 'official' }"
        @click="activeTab = 'official'"
      >
        {{ t('lists.tabs.official') }}
      </button>
      <button
        class="tab-pill"
        :class="{ active: activeTab === 'course' }"
        @click="activeTab = 'course'"
      >
        {{ t('lists.tabs.course') }}
      </button>
      <button
        class="tab-pill"
        :class="{ active: activeTab === 'personal' }"
        @click="activeTab = 'personal'"
      >
        {{ t('lists.tabs.personal') }}
      </button>
    </div>

    <div class="list-grid-wrap">
      <SkeletonBlock v-if="loading && !loadedOnce" preset="card" :rows="6" :loading="true" />

      <div v-else-if="activeTab === 'personal' && !auth.isLoggedIn" class="surface-card">
        <EmptyState variant="forbidden" :title="t('lists.loginRequired')" description="">
          <template #actions>
            <el-button type="primary" @click="router.push('/login?redirect=/lists')">
              {{ t('lists.goLogin') }}
            </el-button>
          </template>
        </EmptyState>
      </div>

      <div v-else-if="loadError && lists.length === 0" class="surface-card">
        <EmptyState variant="error" @retry="fetchLists" />
      </div>

      <div v-else-if="lists.length === 0 && !loading" class="surface-card">
        <EmptyState :title="t('lists.empty')" description="" />
      </div>

      <div v-else v-loading="loading" class="cards-grid">
        <div
          v-for="item in lists"
          :key="item.id"
          class="surface-card list-card hover-lift"
          :class="`accent-${item.cover_theme || 'blue'}`"
          @click="router.push(`/lists/${item.id}`)"
        >
          <div class="card-head">
            <div class="card-title-row">
              <el-icon v-if="item.is_default_favorite" color="var(--favorite)"><StarFilled /></el-icon>
              <el-icon v-else color="var(--brand-primary)"><Collection /></el-icon>
              <h3 class="card-title">{{ item.title }}</h3>
            </div>
            <el-tag v-if="item.visibility === 'private'" size="small" type="info" effect="plain">
              <el-icon class="tag-icon"><Lock /></el-icon> {{ t('lists.badges.private') }}
            </el-tag>
            <el-tag v-else-if="item.is_featured" size="small" type="primary" effect="plain">
              {{ t('lists.badges.featured') }}
            </el-tag>
            <el-tag v-else size="small" type="success" effect="plain">
              <el-icon class="tag-icon"><Unlock /></el-icon> {{ t('lists.visibility.public') }}
            </el-tag>
          </div>

          <p class="card-desc">{{ item.description || t('lists.card.noDescription') }}</p>

          <div class="card-footer">
            <div class="meta-line tabular-nums">
              <span>{{ t('lists.card.problemCount', { count: item.problem_count }) }}</span>
              <span v-if="auth.isLoggedIn">
                {{ t('lists.card.solvedRatio', { solved: item.solved_count, total: item.problem_count }) }}
              </span>
              <span v-else-if="item.owner_nickname">
                {{ t('lists.card.owner', { name: item.owner_nickname }) }}
              </span>
            </div>
            <div class="bar-track">
              <div
                class="bar-fill"
                :style="{
                  width:
                    item.problem_count > 0
                      ? `${Math.round((item.solved_count / item.problem_count) * 100)}%`
                      : '0%',
                }"
              />
            </div>
          </div>
        </div>
      </div>
    </div>

    <el-dialog v-model="createVisible" :title="t('lists.create')" width="480px">
      <el-form label-position="top">
        <el-form-item :label="t('lists.form.title')" required>
          <el-input
            v-model="form.title"
            maxlength="80"
            :placeholder="t('lists.form.titlePlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('lists.form.kind')">
          <el-select v-model="form.kind" class="w-full">
            <el-option
              v-for="k in allowedKinds"
              :key="k.value"
              :label="t(k.labelKey)"
              :value="k.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item :label="t('lists.form.description')">
          <el-input v-model="form.description" type="textarea" :rows="3" />
        </el-form-item>
        <div class="grid-2">
          <el-form-item :label="t('lists.form.visibility')">
            <el-select v-model="form.visibility" class="w-full">
              <el-option :label="t('lists.visibility.public')" value="public" />
              <el-option :label="t('lists.visibility.unlisted')" value="unlisted" />
              <el-option :label="t('lists.visibility.private')" value="private" />
            </el-select>
          </el-form-item>
          <el-form-item :label="t('lists.form.coverTheme')">
            <el-select v-model="form.cover_theme" class="w-full">
              <el-option :label="t('lists.theme.blue')" value="blue" />
              <el-option :label="t('lists.theme.emerald')" value="emerald" />
              <el-option :label="t('lists.theme.purple')" value="purple" />
              <el-option :label="t('lists.theme.amber')" value="amber" />
              <el-option :label="t('lists.theme.rose')" value="rose" />
              <el-option :label="t('lists.theme.cyan')" value="cyan" />
            </el-select>
          </el-form-item>
        </div>
      </el-form>
      <template #footer>
        <el-button @click="createVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="saving" @click="handleCreate">
          {{ t('common.actions.create') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.tag-icon {
  vertical-align: middle;
}

.tabs-bar {
  display: flex;
  gap: 8px;
  margin-bottom: 16px;
}

.tab-pill {
  padding: 7px 16px;
  border-radius: var(--radius-pill);
  border: 1px solid var(--border-default);
  background: var(--bg-surface);
  color: var(--text-secondary);
  font-size: var(--fs-sm);
  font-weight: 500;
  cursor: pointer;
}

.tab-pill.active {
  background: var(--brand-primary);
  border-color: var(--brand-primary);
  color: var(--text-on-brand);
}

.cards-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(290px, 1fr));
  gap: 16px;
}

.list-card {
  padding: var(--space-4);
  cursor: pointer;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: var(--space-3);
  border-top: 3px solid var(--accent, var(--accent-blue));
}

.list-card:hover {
  border-color: var(--brand-primary);
  border-top-color: var(--accent, var(--accent-blue));
}

.card-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--space-2);
}

.card-title-row {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.card-title {
  margin: 0;
  font-size: var(--fs-md);
  font-weight: var(--fw-bold);
}

.card-desc {
  margin: 0;
  font-size: var(--fs-sm);
  color: var(--text-secondary);
  line-height: 1.55;
  min-height: 40px;
}

.meta-line {
  display: flex;
  justify-content: space-between;
  font-size: var(--fs-xs);
  color: var(--text-secondary);
  margin-bottom: 6px;
}

.bar-track {
  height: 6px;
  border-radius: var(--radius-pill);
  background: var(--bg-subtle);
  overflow: hidden;
}

.bar-fill {
  height: 100%;
  border-radius: var(--radius-pill);
  background: var(--brand-primary);
}

.empty-card {
  padding: 40px 20px;
  text-align: center;
  color: var(--text-secondary);
}

.grid-2 {
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: 12px;
}
</style>
