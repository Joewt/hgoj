<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import {
  Search,
  CircleCheckFilled,
  WarningFilled,
  Star,
  StarFilled,
  Plus,
  Refresh,
  View,
  Hide,
  SortUp,
  SortDown,
  Collection,
  ArrowDown,
  ArrowUp,
} from '@element-plus/icons-vue'
import {
  api,
  extractApiError,
  type ProblemBankRow,
  type ProblemListSummary,
  type ProblemStatsResponse,
  type ProblemSummary,
  type TagRow,
} from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import DifficultyBadge from '@/components/DifficultyBadge.vue'
import { useCatalogLabels } from '@/composables/useCatalogLabels'
import {
  DIFFICULTY_OPTIONS,
  RATED_DIFFICULTIES,
  getDifficultyMeta,
  loadHideTagsPref,
  saveHideTagsPref,
} from '@/utils/difficulty'

const { t } = useI18n()
const { bankName, tagName: tagLabel, tagGroupName } = useCatalogLabels()
const route = useRoute()
const router = useRouter()
const auth = useAuthStore()

// Taxonomy & side data
const banks = ref<ProblemBankRow[]>([])
const tags = ref<TagRow[]>([])
const featuredLists = ref<ProblemListSummary[]>([])
const myLists = ref<ProblemListSummary[]>([])
const stats = ref<ProblemStatsResponse | null>(null)

// Filter state (synced with URL query)
const selectedBank = ref<string>('')
const selectedDifficulties = ref<string[]>([])
const selectedTags = ref<string[]>([])
const tagMode = ref<'and' | 'or'>('and')
const selectedStatus = ref<string>('')
const favoriteOnly = ref(false)
const sortBy = ref<string>('id')
const sortOrder = ref<'asc' | 'desc'>('asc')
const queryText = ref('')
const page = ref(1)
const pageSize = ref(20)

// 静态选项只存 value，文案通过 i18n 键在模板中渲染，保证切换语言即时更新
const STATUS_OPTIONS = ['todo', 'attempted', 'solved'] as const
const SORT_OPTIONS = [
  { value: 'id', labelKey: 'problem.filters.sortDefault' },
  { value: 'difficulty', labelKey: 'problem.filters.sortDifficulty' },
  { value: 'ac_rate', labelKey: 'problem.filters.sortAcRate' },
  { value: 'submissions', labelKey: 'problem.filters.sortSubmissions' },
  { value: 'accepted', labelKey: 'problem.filters.sortAccepted' },
] as const
const VISIBILITY_OPTIONS = ['private', 'public'] as const

// UI state
const loading = ref(false)
const pickingRandom = ref(false)
const tagsExpanded = ref(false)
const hideTags = ref(loadHideTagsPref())
const total = ref(0)
const items = ref<ProblemSummary[]>([])

// Quick create personal list modal
const createListVisible = ref(false)
const creatingList = ref(false)
const newListForm = reactive({
  title: '',
  description: '',
  visibility: 'private' as 'private' | 'public',
})

const totalVisibleAcrossBanks = computed(() =>
  banks.value.reduce((acc, b) => acc + b.problem_count, 0),
)

const tagGroups = computed(() => {
  const map = new Map<string, TagRow[]>()
  for (const t of tags.value) {
    const arr = map.get(t.group_name) ?? []
    arr.push(t)
    map.set(t.group_name, arr)
  }
  return Array.from(map.entries()).map(([group, list]) => ({ group, list }))
})

const hotTags = computed(() => {
  const sorted = [...tags.value].sort((a, b) => b.problem_count - a.problem_count || a.sort_order - b.sort_order)
  return sorted.slice(0, 12)
})

const hasActiveFilters = computed(
  () =>
    selectedDifficulties.value.length > 0 ||
    selectedTags.value.length > 0 ||
    !!selectedStatus.value ||
    favoriteOnly.value ||
    !!queryText.value.trim(),
)

const progressPct = computed(() => {
  if (!stats.value || stats.value.total_problems === 0) return 0
  return Math.round((stats.value.solved_total / stats.value.total_problems) * 100)
})

const ringCircumference = 2 * Math.PI * 38
const ringDashOffset = computed(
  () => ringCircumference * (1 - progressPct.value / 100),
)

function statForDifficulty(diffVal: number) {
  return (
    stats.value?.by_difficulty.find((d) => d.difficulty === diffVal) ?? {
      difficulty: diffVal,
      total: 0,
      solved: 0,
      attempted: 0,
    }
  )
}

function hydrateFromRoute() {
  const q = route.query
  selectedBank.value = typeof q.bank === 'string' ? q.bank : ''
  selectedDifficulties.value =
    typeof q.difficulty === 'string' && q.difficulty.trim()
      ? q.difficulty.split(',').filter(Boolean)
      : []
  selectedTags.value =
    typeof q.tags === 'string' && q.tags.trim() ? q.tags.split(',').filter(Boolean) : []
  tagMode.value = q.tag_mode === 'or' ? 'or' : 'and'
  selectedStatus.value = typeof q.status === 'string' ? q.status : ''
  favoriteOnly.value = q.favorite_only === 'true' || q.favorite_only === '1'
  sortBy.value = typeof q.sort === 'string' && q.sort ? q.sort : 'id'
  sortOrder.value = q.order === 'desc' ? 'desc' : 'asc'
  queryText.value = typeof q.q === 'string' ? q.q : ''
  const parsedPage = Number(q.page)
  page.value = Number.isFinite(parsedPage) && parsedPage >= 1 ? parsedPage : 1
}

function syncRouteQuery() {
  const query: Record<string, string> = {}
  if (selectedBank.value) query.bank = selectedBank.value
  if (selectedDifficulties.value.length > 0) query.difficulty = selectedDifficulties.value.join(',')
  if (selectedTags.value.length > 0) {
    query.tags = selectedTags.value.join(',')
    if (tagMode.value === 'or') query.tag_mode = 'or'
  }
  if (selectedStatus.value) query.status = selectedStatus.value
  if (favoriteOnly.value) query.favorite_only = '1'
  if (sortBy.value !== 'id') query.sort = sortBy.value
  if (sortOrder.value !== 'asc') query.order = sortOrder.value
  if (queryText.value.trim()) query.q = queryText.value.trim()
  if (page.value > 1) query.page = String(page.value)

  router.replace({ path: '/problems', query })
}

async function fetchMeta() {
  const [banksRes, tagsRes, statsRes, featuredRes] = await Promise.all([
    api.GET('/api/v1/problem-banks'),
    api.GET('/api/v1/tags', {
      params: { query: { bank: selectedBank.value || undefined } },
    }),
    api.GET('/api/v1/problems/stats', {
      params: { query: { bank: selectedBank.value || undefined } },
    }),
    api.GET('/api/v1/problem-lists', {
      params: { query: { kind: 'official', featured: true } },
    }),
  ])
  if (banksRes.data) banks.value = banksRes.data
  if (tagsRes.data) tags.value = tagsRes.data
  if (statsRes.data) stats.value = statsRes.data
  if (featuredRes.data) featuredLists.value = featuredRes.data
}

async function fetchMyLists() {
  if (!auth.isLoggedIn) {
    myLists.value = []
    return
  }
  const { data } = await api.GET('/api/v1/problem-lists', {
    params: { query: { kind: 'personal', mine: true } },
  })
  if (data) myLists.value = data
}

async function fetchProblems() {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/problems', {
      params: {
        query: {
          q: queryText.value.trim() || undefined,
          bank: selectedBank.value || undefined,
          difficulty:
            selectedDifficulties.value.length > 0
              ? selectedDifficulties.value.join(',')
              : undefined,
          tags: selectedTags.value.length > 0 ? selectedTags.value.join(',') : undefined,
          tag_mode: selectedTags.value.length > 1 ? tagMode.value : undefined,
          status: auth.isLoggedIn && selectedStatus.value ? selectedStatus.value : undefined,
          favorite_only: auth.isLoggedIn && favoriteOnly.value ? true : undefined,
          sort: sortBy.value,
          order: sortOrder.value,
          page: page.value,
          page_size: pageSize.value,
        },
      },
    })
    if (data) {
      items.value = data.items
      total.value = data.total
    }
  } finally {
    loading.value = false
  }
}

function applyFilters(resetPage = true) {
  if (resetPage) page.value = 1
  syncRouteQuery()
  fetchProblems()
}

function selectBank(slug: string) {
  if (selectedBank.value === slug) return
  selectedBank.value = slug
  page.value = 1
  syncRouteQuery()
  fetchMeta()
  fetchProblems()
}

function toggleTag(slug: string) {
  const idx = selectedTags.value.indexOf(slug)
  if (idx >= 0) {
    selectedTags.value.splice(idx, 1)
  } else {
    selectedTags.value.push(slug)
  }
  applyFilters(true)
}

function toggleDifficultyQuick(code: string) {
  if (selectedDifficulties.value.length === 1 && selectedDifficulties.value[0] === code) {
    selectedDifficulties.value = []
  } else {
    selectedDifficulties.value = [code]
  }
  applyFilters(true)
}

function clearAllFilters() {
  selectedDifficulties.value = []
  selectedTags.value = []
  tagMode.value = 'and'
  selectedStatus.value = ''
  favoriteOnly.value = false
  queryText.value = ''
  applyFilters(true)
}

function toggleSortOrder() {
  sortOrder.value = sortOrder.value === 'asc' ? 'desc' : 'asc'
  applyFilters(false)
}

function toggleHideTags() {
  hideTags.value = !hideTags.value
  saveHideTagsPref(hideTags.value)
}

async function pickRandom() {
  pickingRandom.value = true
  try {
    const queryParams = {
      q: queryText.value.trim() || undefined,
      bank: selectedBank.value || undefined,
      difficulty:
        selectedDifficulties.value.length > 0
          ? selectedDifficulties.value.join(',')
          : undefined,
      tags: selectedTags.value.length > 0 ? selectedTags.value.join(',') : undefined,
      tag_mode: selectedTags.value.length > 1 ? tagMode.value : undefined,
      status: auth.isLoggedIn && selectedStatus.value ? selectedStatus.value : undefined,
      favorite_only: auth.isLoggedIn && favoriteOnly.value ? true : undefined,
      exclude_solved: true,
    }
    let res = await api.GET('/api/v1/problems/random', { params: { query: queryParams } })
    if (!res.data) {
      // Fallback: allow already solved problems if user solved everything in current filter
      res = await api.GET('/api/v1/problems/random', {
        params: { query: { ...queryParams, exclude_solved: false } },
      })
    }
    if (res.data) {
      router.push(`/problems/${res.data.problem_id}`)
    } else {
      ElMessage.warning(t('problem.messages.randomEmpty'))
    }
  } finally {
    pickingRandom.value = false
  }
}

async function toggleFavorite(row: ProblemSummary, e: Event) {
  e.stopPropagation()
  if (!auth.isLoggedIn) {
    ElMessage.info(t('problem.messages.loginRequiredToFavorite'))
    router.push({ path: '/login', query: { redirect: route.fullPath } })
    return
  }
  const target = !row.is_favorited
  const { data, error } = target
    ? await api.POST('/api/v1/problems/{id}/favorite', { params: { path: { id: row.id } } })
    : await api.DELETE('/api/v1/problems/{id}/favorite', { params: { path: { id: row.id } } })
  if (error || !data) {
    ElMessage.error(extractApiError(error, 'common.hints.operationFailed'))
    return
  }
  row.is_favorited = data.is_favorited
  ElMessage.success(
    data.is_favorited ? t('problem.messages.favoriteAdded') : t('problem.messages.favoriteRemoved'),
  )
  fetchMyLists()
  if (favoriteOnly.value && !data.is_favorited) {
    fetchProblems()
  }
}

async function handleCreateList() {
  if (!newListForm.title.trim()) {
    ElMessage.warning(t('problem.createList.nameRequired'))
    return
  }
  creatingList.value = true
  try {
    const { data, error } = await api.POST('/api/v1/problem-lists', {
      body: {
        title: newListForm.title.trim(),
        description: newListForm.description.trim(),
        kind: 'personal',
        visibility: newListForm.visibility,
      },
    })
    if (error || !data) throw new Error(extractApiError(error, 'problem.createList.failed'))
    ElMessage.success(t('problem.createList.success'))
    createListVisible.value = false
    newListForm.title = ''
    newListForm.description = ''
    newListForm.visibility = 'private'
    await fetchMyLists()
  } catch (err: unknown) {
    ElMessage.error(err instanceof Error ? err.message : t('problem.createList.failed'))
  } finally {
    creatingList.value = false
  }
}

function acRate(row: ProblemSummary): string {
  if (!row.submission_count) return '0.0%'
  return `${((row.accepted_count / row.submission_count) * 100).toFixed(1)}%`
}

function tagNameBySlug(slug: string): string {
  const found = tags.value.find((tag) => tag.slug === slug)
  return found ? tagLabel(found) : tagLabel({ slug })
}

function diffLabelByCode(code: string): string {
  const meta = DIFFICULTY_OPTIONS.find((d) => d.code === code || String(d.value) === code)
  return meta ? t(meta.labelKey) : code
}

function statusLabelOf(code: string): string {
  if (code === 'solved') return t('problem.filters.statusSolved')
  if (code === 'attempted') return t('problem.filters.statusAttempted')
  return t('problem.filters.statusTodo')
}

function visibilityLabelOf(value: string): string {
  return value === 'public' ? t('problem.createList.public') : t('problem.createList.private')
}

watch(page, () => {
  syncRouteQuery()
  fetchProblems()
})

watch(
  () => auth.isLoggedIn,
  () => {
    fetchMeta()
    fetchMyLists()
    fetchProblems()
  },
)

onMounted(async () => {
  hydrateFromRoute()
  await Promise.all([fetchMeta(), fetchMyLists(), fetchProblems()])
})
</script>

<template>
  <div class="page-container problemset-page">
    <!-- Top Problem Bank Tabs -->
    <div class="bank-tabs-bar">
      <div class="bank-tabs">
        <button
          class="bank-tab"
          :class="{ active: selectedBank === '' }"
          @click="selectBank('')"
        >
          <span>{{ t('problem.allProblems') }}</span>
          <span class="tab-count tabular-nums">{{ totalVisibleAcrossBanks }}</span>
        </button>
        <button
          v-for="b in banks"
          :key="b.id"
          class="bank-tab"
          :class="{ active: selectedBank === b.slug }"
          @click="selectBank(b.slug)"
        >
          <span>{{ bankName(b) }}</span>
          <span class="tab-count tabular-nums">{{ b.problem_count }}</span>
        </button>
      </div>
      <router-link to="/lists" class="all-lists-link">
        <el-icon><Collection /></el-icon>
        <span>{{ t('problem.listSquare') }}</span>
      </router-link>
    </div>

    <div class="main-grid">
      <!-- Left Main Column -->
      <div class="left-col">
        <!-- Featured Official Study Plans -->
        <section v-if="featuredLists.length > 0" class="featured-section">
          <div class="section-head">
            <span class="section-label">{{ t('problem.featured.heading') }}</span>
            <router-link to="/lists" class="more-link">{{ t('problem.featured.viewAll') }}</router-link>
          </div>
          <div class="featured-grid">
            <div
              v-for="lst in featuredLists"
              :key="lst.id"
              class="study-card"
              :class="`theme-${lst.cover_theme}`"
              @click="router.push(`/lists/${lst.id}`)"
            >
              <div class="study-card-top">
                <div class="study-title">{{ lst.title }}</div>
                <div class="study-desc">{{ lst.description || t('problem.featured.defaultDescription') }}</div>
              </div>
              <div class="study-footer">
                <div class="study-progress-text tabular-nums">
                  <span v-if="auth.isLoggedIn">
                    {{ t('problem.featured.solvedProgress', { solved: lst.solved_count, total: lst.problem_count }) }}
                  </span>
                  <span v-else>{{ t('problem.featured.problemCount', { count: lst.problem_count }) }}</span>
                </div>
                <div class="study-bar">
                  <div
                    class="study-bar-fill"
                    :style="{
                      width:
                        lst.problem_count > 0
                          ? `${Math.round((lst.solved_count / lst.problem_count) * 100)}%`
                          : '0%',
                    }"
                  />
                </div>
              </div>
            </div>
          </div>
        </section>

        <!-- Collapsible Algorithm Tag Cloud -->
        <section v-if="tags.length > 0" class="surface-card tag-cloud-card">
          <div v-if="!tagsExpanded" class="tag-cloud-compact">
            <div class="tag-pills-row">
              <button
                v-for="tag in hotTags"
                :key="tag.id"
                class="tag-pill"
                :class="{ active: selectedTags.includes(tag.slug) }"
                @click="toggleTag(tag.slug)"
              >
                <span class="tag-dot" :style="{ backgroundColor: tag.color }" />
                <span>{{ tagLabel(tag) }}</span>
                <span class="tag-count tabular-nums">{{ tag.problem_count }}</span>
              </button>
            </div>
            <button class="expand-btn" @click="tagsExpanded = true">
              <span>{{ t('problem.tags.expandAll', { count: tags.length }) }}</span>
              <el-icon><ArrowDown /></el-icon>
            </button>
          </div>

          <div v-else class="tag-cloud-expanded">
            <div class="tag-expanded-head">
              <span class="tag-expanded-title">{{ t('problem.tags.filterTitle') }}</span>
              <div class="tag-expanded-actions">
                <el-radio-group
                  v-if="selectedTags.length >= 2"
                  v-model="tagMode"
                  size="small"
                  @change="applyFilters(true)"
                >
                  <el-radio-button value="and">{{ t('problem.tags.and') }}</el-radio-button>
                  <el-radio-button value="or">{{ t('problem.tags.or') }}</el-radio-button>
                </el-radio-group>
                <button class="expand-btn" @click="tagsExpanded = false">
                  <span>{{ t('problem.tags.collapse') }}</span>
                  <el-icon><ArrowUp /></el-icon>
                </button>
              </div>
            </div>
            <div class="tag-groups-list">
              <div v-for="grp in tagGroups" :key="grp.group" class="tag-group-row">
                <span class="tag-group-name">{{ tagGroupName(grp.group) }}</span>
                <div class="tag-pills-row">
                  <button
                    v-for="tag in grp.list"
                    :key="tag.id"
                    class="tag-pill"
                    :class="{ active: selectedTags.includes(tag.slug) }"
                    @click="toggleTag(tag.slug)"
                  >
                    <span class="tag-dot" :style="{ backgroundColor: tag.color }" />
                    <span>{{ tagLabel(tag) }}</span>
                    <span class="tag-count tabular-nums">{{ tag.problem_count }}</span>
                  </button>
                </div>
              </div>
            </div>
          </div>
        </section>

        <!-- Filter & Sort Toolbar -->
        <section class="surface-card toolbar-card">
          <div class="toolbar-row">
            <el-select
              v-model="selectedDifficulties"
              multiple
              collapse-tags
              clearable
              :placeholder="t('problem.filters.difficultyPlaceholder')"
              style="width: 150px"
              @change="applyFilters(true)"
            >
              <el-option
                v-for="d in DIFFICULTY_OPTIONS"
                :key="d.code"
                :label="t(d.labelKey)"
                :value="d.code"
              />
            </el-select>

            <el-select
              v-if="auth.isLoggedIn"
              v-model="selectedStatus"
              clearable
              :placeholder="t('problem.filters.statusPlaceholder')"
              style="width: 118px"
              @change="applyFilters(true)"
            >
              <el-option
                v-for="s in STATUS_OPTIONS"
                :key="s"
                :label="statusLabelOf(s)"
                :value="s"
              />
            </el-select>

            <div class="sort-group">
              <el-select
                v-model="sortBy"
                style="width: 150px"
                @change="applyFilters(false)"
              >
                <el-option
                  v-for="o in SORT_OPTIONS"
                  :key="o.value"
                  :label="t(o.labelKey)"
                  :value="o.value"
                />
              </el-select>
              <el-button
                :title="sortOrder === 'asc' ? t('problem.filters.sortAscTitle') : t('problem.filters.sortDescTitle')"
                @click="toggleSortOrder"
              >
                <el-icon><SortUp v-if="sortOrder === 'asc'" /><SortDown v-else /></el-icon>
              </el-button>
            </div>

            <el-input
              v-model="queryText"
              :placeholder="t('problem.filters.searchPlaceholder')"
              clearable
              class="search-input"
              @keyup.enter="applyFilters(true)"
              @clear="applyFilters(true)"
            >
              <template #prefix>
                <el-icon><Search /></el-icon>
              </template>
            </el-input>

            <el-button
              v-if="auth.isLoggedIn"
              :type="favoriteOnly ? 'warning' : undefined"
              :plain="!favoriteOnly"
              @click="favoriteOnly = !favoriteOnly; applyFilters(true)"
            >
              <el-icon style="margin-right: 4px"><StarFilled v-if="favoriteOnly" /><Star v-else /></el-icon>
              {{ t('problem.filters.favorite') }}
            </el-button>

            <el-button type="primary" plain :loading="pickingRandom" @click="pickRandom">
              <el-icon style="margin-right: 4px"><Refresh /></el-icon>
              {{ t('problem.filters.random') }}
            </el-button>

            <el-tooltip :content="hideTags ? t('problem.tags.hideTooltipHidden') : t('problem.tags.hideTooltipVisible')">
              <el-button text @click="toggleHideTags">
                <el-icon style="margin-right: 4px"><Hide v-if="hideTags" /><View v-else /></el-icon>
                {{ hideTags ? t('problem.tags.hidden') : t('problem.tags.show') }}
              </el-button>
            </el-tooltip>
          </div>

          <!-- Active Filter Chips -->
          <div v-if="hasActiveFilters" class="active-chips-row">
            <span class="chips-label">{{ t('problem.filters.activeLabel') }}</span>
            <el-tag
              v-for="d in selectedDifficulties"
              :key="`d-${d}`"
              closable
              size="small"
              @close="selectedDifficulties = selectedDifficulties.filter((x) => x !== d); applyFilters(true)"
            >
              {{ t('problem.filters.difficultyChip', { name: diffLabelByCode(d) }) }}
            </el-tag>
            <el-tag
              v-for="slug in selectedTags"
              :key="`t-${slug}`"
              closable
              size="small"
              type="primary"
              @close="toggleTag(slug)"
            >
              {{ tagNameBySlug(slug) }}
            </el-tag>
            <el-tag
              v-if="selectedTags.length >= 2"
              size="small"
              effect="plain"
              style="cursor: pointer"
              @click="tagMode = tagMode === 'and' ? 'or' : 'and'; applyFilters(true)"
            >
              {{ t('problem.filters.modeChip', { mode: tagMode.toUpperCase() }) }}
            </el-tag>
            <el-tag
              v-if="selectedStatus"
              closable
              size="small"
              type="success"
              @close="selectedStatus = ''; applyFilters(true)"
            >
              {{ t('problem.filters.statusChip', { status: statusLabelOf(selectedStatus) }) }}
            </el-tag>
            <el-tag
              v-if="favoriteOnly"
              closable
              size="small"
              type="warning"
              @close="favoriteOnly = false; applyFilters(true)"
            >
              {{ t('problem.filters.favoriteOnly') }}
            </el-tag>
            <el-button link type="primary" size="small" @click="clearAllFilters">{{ t('problem.filters.clearAll') }}</el-button>
          </div>
        </section>

        <!-- Problem Table -->
        <section class="surface-card table-wrap">
          <el-table
            v-loading="loading"
            :data="items"
            style="width: 100%"
            row-class-name="clickable-row"
            @row-click="(row: ProblemSummary) => router.push(`/problems/${row.id}`)"
          >
            <el-table-column :label="t('common.fields.status')" width="84" align="center">
              <template #default="{ row }">
                <el-icon v-if="row.user_status === 'solved'" color="var(--verdict-ac)" :size="18">
                  <CircleCheckFilled />
                </el-icon>
                <el-icon v-else-if="row.user_status === 'attempted'" color="var(--verdict-tle)" :size="18">
                  <WarningFilled />
                </el-icon>
                <span v-else class="status-empty">-</span>
              </template>
            </el-table-column>

            <el-table-column prop="id" label="#" width="72">
              <template #default="{ row }">
                <span class="mono tabular-nums id-text">{{ row.id }}</span>
              </template>
            </el-table-column>

            <el-table-column prop="title" :label="t('common.fields.problem')" min-width="260">
              <template #default="{ row }">
                <div class="title-cell">
                  <div class="title-line">
                    <span class="problem-title">{{ row.title }}</span>
                    <el-tag v-if="row.is_special_judge" size="small" type="warning" effect="plain">
                      SPJ
                    </el-tag>
                  </div>
                  <div v-if="!hideTags && row.tags && row.tags.length > 0" class="row-tags">
                    <span
                      v-for="tag in row.tags.slice(0, 3)"
                      :key="tag.id"
                      class="mini-tag"
                      @click.stop="toggleTag(tag.slug)"
                    >
                      {{ tag.name }}
                    </span>
                    <span v-if="row.tags.length > 3" class="mini-tag muted">
                      +{{ row.tags.length - 3 }}
                    </span>
                  </div>
                </div>
              </template>
            </el-table-column>

            <el-table-column :label="t('common.fields.difficulty')" width="116" align="center">
              <template #default="{ row }">
                <DifficultyBadge :difficulty="row.difficulty" />
              </template>
            </el-table-column>

            <el-table-column :label="t('problem.table.acceptRate')" width="132" align="right">
              <template #default="{ row }">
                <div class="rate-cell tabular-nums">
                  <span class="rate-main">{{ acRate(row) }}</span>
                  <span class="rate-sub">{{ row.accepted_count }}/{{ row.submission_count }}</span>
                </div>
              </template>
            </el-table-column>

            <el-table-column label="" width="48" align="center">
              <template #default="{ row }">
                <button
                  class="fav-btn"
                  :class="{ active: row.is_favorited }"
                  :title="row.is_favorited ? t('problem.table.favoriteRemove') : t('problem.table.favoriteAdd')"
                  @click="toggleFavorite(row, $event)"
                >
                  <el-icon :size="16">
                    <StarFilled v-if="row.is_favorited" />
                    <Star v-else />
                  </el-icon>
                </button>
              </template>
            </el-table-column>
          </el-table>

          <div class="pagination-row">
            <el-pagination
              v-model:current-page="page"
              :page-size="pageSize"
              :total="total"
              layout="total, prev, pager, next"
              background
            />
          </div>
        </section>
      </div>

      <!-- Right Sidebar: Progress Dashboard & My Lists -->
      <aside class="right-col">
        <div class="surface-card side-card">
          <div class="side-card-head">
            <h3>{{ auth.isLoggedIn ? t('problem.sidebar.myProgress') : t('problem.sidebar.difficultyDistribution') }}</h3>
            <span v-if="selectedBank" class="scope-hint">
              {{ bankName(banks.find((b) => b.slug === selectedBank)) }}
            </span>
          </div>

          <div class="progress-overview">
            <div class="ring-wrap">
              <svg viewBox="0 0 92 92" class="progress-ring">
                <circle cx="46" cy="46" r="38" class="ring-bg" />
                <circle
                  cx="46"
                  cy="46"
                  r="38"
                  class="ring-fill"
                  :stroke-dasharray="ringCircumference"
                  :stroke-dashoffset="ringDashOffset"
                />
              </svg>
              <div class="ring-center tabular-nums">
                <div class="ring-num">{{ stats?.solved_total ?? 0 }}</div>
                <div class="ring-den">/ {{ stats?.total_problems ?? 0 }}</div>
              </div>
            </div>

            <div class="diff-bars">
              <div
                v-for="d in RATED_DIFFICULTIES"
                :key="d.code"
                class="diff-bar-item"
                @click="toggleDifficultyQuick(d.code)"
              >
                <div class="diff-bar-head">
                  <span class="diff-label" :style="{ color: d.colorVar }">{{ t(d.labelKey) }}</span>
                  <span class="diff-num tabular-nums">
                    <template v-if="auth.isLoggedIn">
                      <strong>{{ statForDifficulty(d.value).solved }}</strong>/{{ statForDifficulty(d.value).total }}
                    </template>
                    <template v-else>
                      {{ t('problem.sidebar.problemCount', { count: statForDifficulty(d.value).total }) }}
                    </template>
                  </span>
                </div>
                <div class="diff-track">
                  <div
                    class="diff-fill"
                    :style="{
                      backgroundColor: d.colorVar,
                      width:
                        statForDifficulty(d.value).total > 0
                          ? `${Math.round((statForDifficulty(d.value).solved / statForDifficulty(d.value).total) * 100)}%`
                          : '0%',
                    }"
                  />
                </div>
              </div>
              <div
                v-if="statForDifficulty(0).total > 0"
                class="diff-bar-item"
                @click="toggleDifficultyQuick('unrated')"
              >
                <div class="diff-bar-head">
                  <span class="diff-label" :style="{ color: getDifficultyMeta(0).colorVar }">
                    {{ t('common.difficulty.unrated') }}
                  </span>
                  <span class="diff-num tabular-nums">
                    <template v-if="auth.isLoggedIn">
                      <strong>{{ statForDifficulty(0).solved }}</strong>/{{ statForDifficulty(0).total }}
                    </template>
                    <template v-else>
                      {{ t('problem.sidebar.problemCount', { count: statForDifficulty(0).total }) }}
                    </template>
                  </span>
                </div>
              </div>
            </div>
          </div>

          <div class="side-action">
            <el-button
              v-if="auth.isLoggedIn"
              type="primary"
              plain
              style="width: 100%"
              @click="selectedStatus = 'todo'; applyFilters(true)"
            >
              {{ t('problem.sidebar.goUnsolved') }}
            </el-button>
            <el-button
              v-else
              type="primary"
              style="width: 100%"
              @click="router.push({ path: '/login', query: { redirect: route.fullPath } })"
            >
              {{ t('problem.sidebar.loginToTrack') }}
            </el-button>
          </div>
        </div>

        <!-- My Personal Lists & Favorites -->
        <div v-if="auth.isLoggedIn" class="surface-card side-card">
          <div class="side-card-head">
            <h3>{{ t('problem.sidebar.myLists') }}</h3>
            <el-button size="small" text type="primary" :icon="Plus" @click="createListVisible = true">
              {{ t('problem.sidebar.newList') }}
            </el-button>
          </div>

          <div v-if="myLists.length === 0" class="empty-lists">
            {{ t('problem.sidebar.emptyLists') }}
          </div>
          <div v-else class="my-lists-items">
            <div
              v-for="ml in myLists"
              :key="ml.id"
              class="my-list-row"
              @click="router.push(`/lists/${ml.id}`)"
            >
              <div class="my-list-left">
                <el-icon :color="ml.is_default_favorite ? '#f59e0b' : 'var(--brand-primary)'">
                  <StarFilled v-if="ml.is_default_favorite" />
                  <Collection v-else />
                </el-icon>
                <span class="my-list-title">{{ ml.title }}</span>
              </div>
              <span class="my-list-count tabular-nums">
                {{ ml.solved_count }}/{{ ml.problem_count }}
              </span>
            </div>
          </div>
        </div>
      </aside>
    </div>

    <!-- Quick Create Personal List Dialog -->
    <el-dialog v-model="createListVisible" :title="t('problem.createList.title')" width="440px">
      <el-form label-position="top">
        <el-form-item :label="t('problem.createList.name')" required>
          <el-input
            v-model="newListForm.title"
            maxlength="80"
            :placeholder="t('problem.createList.namePlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('problem.createList.description')">
          <el-input
            v-model="newListForm.description"
            type="textarea"
            :rows="3"
            :placeholder="t('problem.createList.descriptionPlaceholder')"
          />
        </el-form-item>
        <el-form-item :label="t('problem.createList.visibility')">
          <el-radio-group v-model="newListForm.visibility">
            <el-radio v-for="v in VISIBILITY_OPTIONS" :key="v" :value="v">
              {{ visibilityLabelOf(v) }}
            </el-radio>
          </el-radio-group>
        </el-form-item>
      </el-form>
      <template #footer>
        <el-button @click="createListVisible = false">{{ t('common.actions.cancel') }}</el-button>
        <el-button type="primary" :loading="creatingList" @click="handleCreateList">
          {{ t('common.actions.create') }}
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.problemset-page {
  max-width: 1320px;
}

.bank-tabs-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 16px;
  flex-wrap: wrap;
}

.bank-tabs {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.bank-tab {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 7px 14px;
  border-radius: 999px;
  border: 1px solid var(--border-default);
  background: var(--bg-surface);
  color: var(--text-secondary);
  font-size: 13.5px;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.15s;
}

.bank-tab:hover {
  color: var(--text-primary);
  border-color: var(--brand-primary);
}

.bank-tab.active {
  background: var(--brand-primary);
  border-color: var(--brand-primary);
  color: #fff;
}

.tab-count {
  font-size: 12px;
  opacity: 0.8;
}

.all-lists-link {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  text-decoration: none;
  font-size: 13.5px;
  font-weight: 500;
  color: var(--brand-primary);
  padding: 6px 12px;
  border-radius: 8px;
  background: var(--bg-surface);
  border: 1px solid var(--border-default);
}

.all-lists-link:hover {
  background: var(--bg-subtle);
}

.main-grid {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 290px;
  gap: 18px;
  align-items: start;
}

.left-col {
  display: flex;
  flex-direction: column;
  gap: 14px;
  min-width: 0;
}

.right-col {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

@media (max-width: 1024px) {
  .main-grid {
    grid-template-columns: 1fr;
  }
  .right-col {
    order: -1;
  }
}

.featured-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.section-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.section-label {
  font-size: 13.5px;
  font-weight: 600;
  color: var(--text-secondary);
}

.more-link {
  font-size: 12.5px;
  color: var(--brand-primary);
  text-decoration: none;
}

.featured-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
  gap: 12px;
}

.study-card {
  border-radius: 10px;
  padding: 14px;
  border: 1px solid var(--border-default);
  background: var(--bg-surface);
  cursor: pointer;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 12px;
  transition: transform 0.15s, border-color 0.15s;
  border-top-width: 3px;
}

.study-card:hover {
  transform: translateY(-2px);
  border-color: var(--brand-primary);
}

.study-card.theme-blue { border-top-color: #2563eb; }
.study-card.theme-emerald { border-top-color: #16a34a; }
.study-card.theme-purple { border-top-color: #7c3aed; }
.study-card.theme-amber { border-top-color: #d97706; }
.study-card.theme-rose { border-top-color: #e11d48; }
.study-card.theme-cyan { border-top-color: #0284c7; }

.study-title {
  font-size: 14.5px;
  font-weight: 700;
  color: var(--text-primary);
  margin-bottom: 4px;
}

.study-desc {
  font-size: 12px;
  color: var(--text-secondary);
  line-height: 1.45;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

.study-progress-text {
  font-size: 11.5px;
  color: var(--text-secondary);
  margin-bottom: 5px;
}

.study-bar {
  height: 5px;
  border-radius: 999px;
  background: var(--bg-subtle);
  overflow: hidden;
}

.study-bar-fill {
  height: 100%;
  border-radius: 999px;
  background: var(--brand-primary);
  transition: width 0.25s;
}

.tag-cloud-card {
  padding: 12px 14px;
}

.tag-cloud-compact {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}

.tag-pills-row {
  display: flex;
  flex-wrap: wrap;
  gap: 7px;
  flex: 1;
}

.tag-pill {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 4px 10px;
  border-radius: 999px;
  border: 1px solid var(--border-default);
  background: var(--bg-subtle);
  color: var(--text-primary);
  font-size: 12.5px;
  cursor: pointer;
  transition: all 0.15s;
}

.tag-pill:hover {
  border-color: var(--brand-primary);
}

.tag-pill.active {
  background: var(--brand-primary);
  border-color: var(--brand-primary);
  color: #fff;
}

.tag-pill.active .tag-dot {
  background-color: #fff !important;
}

.tag-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
}

.tag-count {
  font-size: 11.5px;
  opacity: 0.72;
}

.expand-btn {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  border: none;
  background: transparent;
  color: var(--text-secondary);
  font-size: 12.5px;
  cursor: pointer;
  white-space: nowrap;
  padding: 4px 6px;
}

.expand-btn:hover {
  color: var(--brand-primary);
}

.tag-expanded-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 10px;
  flex-wrap: wrap;
  gap: 8px;
}

.tag-expanded-title {
  font-size: 13px;
  font-weight: 600;
  color: var(--text-primary);
}

.tag-expanded-actions {
  display: flex;
  align-items: center;
  gap: 10px;
}

.tag-groups-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.tag-group-row {
  display: flex;
  align-items: flex-start;
  gap: 10px;
}

.tag-group-name {
  width: 82px;
  flex-shrink: 0;
  font-size: 12px;
  font-weight: 600;
  color: var(--text-secondary);
  padding-top: 5px;
}

.toolbar-card {
  padding: 12px 14px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.toolbar-row {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.sort-group {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

.search-input {
  flex: 1;
  min-width: 180px;
}

.active-chips-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  padding-top: 6px;
  border-top: 1px solid var(--border-default);
}

.chips-label {
  font-size: 12px;
  color: var(--text-secondary);
}

.table-wrap {
  overflow: hidden;
}

.id-text {
  font-weight: 600;
  color: var(--text-secondary);
}

.title-cell {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.title-line {
  display: flex;
  align-items: center;
  gap: 8px;
}

.problem-title {
  font-weight: 500;
  color: var(--text-primary);
}

.row-tags {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}

.mini-tag {
  font-size: 11px;
  padding: 1px 6px;
  border-radius: 4px;
  background: var(--bg-subtle);
  color: var(--text-secondary);
  border: 1px solid var(--border-default);
}

.mini-tag:hover {
  color: var(--brand-primary);
  border-color: var(--brand-primary);
}

.mini-tag.muted {
  opacity: 0.7;
}

.rate-cell {
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  line-height: 1.3;
}

.rate-main {
  font-size: 13px;
  font-weight: 600;
  color: var(--text-primary);
}

.rate-sub {
  font-size: 11.5px;
  color: var(--text-secondary);
}

.fav-btn {
  border: none;
  background: transparent;
  color: var(--text-secondary);
  cursor: pointer;
  padding: 4px;
  border-radius: 6px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.fav-btn:hover {
  background: var(--bg-subtle);
  color: #f59e0b;
}

.fav-btn.active {
  color: #f59e0b;
}

.status-empty {
  color: var(--text-secondary);
  opacity: 0.4;
}

.pagination-row {
  padding: 14px 16px;
  display: flex;
  justify-content: flex-end;
  border-top: 1px solid var(--border-default);
}

:deep(.clickable-row) {
  cursor: pointer;
}

/* Sidebar Cards */
.side-card {
  padding: 16px;
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.side-card-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.side-card-head h3 {
  margin: 0;
  font-size: 15px;
  font-weight: 700;
}

.scope-hint {
  font-size: 12px;
  color: var(--text-secondary);
}

.progress-overview {
  display: flex;
  align-items: center;
  gap: 14px;
}

.ring-wrap {
  position: relative;
  width: 92px;
  height: 92px;
  flex-shrink: 0;
}

.progress-ring {
  width: 92px;
  height: 92px;
  transform: rotate(-90deg);
}

.ring-bg {
  fill: none;
  stroke: var(--bg-subtle);
  stroke-width: 7;
}

.ring-fill {
  fill: none;
  stroke: var(--verdict-ac);
  stroke-width: 7;
  stroke-linecap: round;
  transition: stroke-dashoffset 0.35s ease;
}

.ring-center {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  line-height: 1.2;
}

.ring-num {
  font-size: 20px;
  font-weight: 800;
  color: var(--text-primary);
}

.ring-den {
  font-size: 11.5px;
  color: var(--text-secondary);
}

.diff-bars {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.diff-bar-item {
  cursor: pointer;
}

.diff-bar-head {
  display: flex;
  justify-content: space-between;
  font-size: 12px;
  margin-bottom: 3px;
}

.diff-label {
  font-weight: 600;
}

.diff-num {
  color: var(--text-secondary);
}

.diff-num strong {
  color: var(--text-primary);
}

.diff-track {
  height: 5px;
  border-radius: 999px;
  background: var(--bg-subtle);
  overflow: hidden;
}

.diff-fill {
  height: 100%;
  border-radius: 999px;
  transition: width 0.25s;
}

.empty-lists {
  font-size: 12.5px;
  color: var(--text-secondary);
  line-height: 1.6;
}

.my-lists-items {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.my-list-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 10px;
  border-radius: 8px;
  background: var(--bg-subtle);
  cursor: pointer;
  transition: background 0.15s;
}

.my-list-row:hover {
  background: var(--border-default);
}

.my-list-left {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.my-list-title {
  font-size: 13px;
  font-weight: 500;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.my-list-count {
  font-size: 12px;
  color: var(--text-secondary);
  flex-shrink: 0;
}
</style>
