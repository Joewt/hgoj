<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { Collection, Filter } from '@element-plus/icons-vue'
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
import { useCatalogLabels } from '@/composables/useCatalogLabels'
import { loadHideTagsPref, saveHideTagsPref } from '@/utils/difficulty'
import { readSidebarCollapsed, writeSidebarCollapsed } from '@/utils/problemLayout'
import StudyListCard from './StudyListCard.vue'
import ProblemFilterBar from './ProblemFilterBar.vue'
import ProblemFilterDrawer from './ProblemFilterDrawer.vue'
import ProblemTable from './ProblemTable.vue'
import ProblemSidebar from './ProblemSidebar.vue'

const { t } = useI18n()
const { bankName } = useCatalogLabels()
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

const VISIBILITY_OPTIONS = ['private', 'public'] as const

// UI state
const loading = ref(false)
const loadError = ref<string | null>(null)
const pickingRandom = ref(false)
const hideTags = ref(loadHideTagsPref())
const total = ref(0)
const items = ref<ProblemSummary[]>([])
const sidebarCollapsed = ref(false)
const filterDrawerOpen = ref(false)

const activeFilterCount = computed(
  () =>
    selectedDifficulties.value.length +
    selectedTags.value.length +
    (selectedStatus.value ? 1 : 0) +
    (favoriteOnly.value ? 1 : 0) +
    (queryText.value.trim() ? 1 : 0),
)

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

const hasActiveFilters = computed(
  () =>
    selectedDifficulties.value.length > 0 ||
    selectedTags.value.length > 0 ||
    !!selectedStatus.value ||
    favoriteOnly.value ||
    !!queryText.value.trim(),
)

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
  loadError.value = null
  try {
    const { data, error } = await api.GET('/api/v1/problems', {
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
    if (error || !data) {
      loadError.value = extractApiError(error, 'common.hints.loadFailed')
      return
    }
    items.value = data.items
    total.value = data.total
  } catch (err: unknown) {
    loadError.value = err instanceof Error ? err.message : t('common.hints.loadFailed')
  } finally {
    loading.value = false
  }
}

function applyFilters(resetPage = true) {
  if (resetPage && page.value !== 1) {
    // The page watcher below performs the route sync and refresh.
    page.value = 1
    return
  }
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

function toggleSidebar() {
  sidebarCollapsed.value = !sidebarCollapsed.value
  writeSidebarCollapsed(sidebarCollapsed.value)
}

function openFilterDrawer() {
  filterDrawerOpen.value = true
}

function applyDrawerFilters() {
  applyFilters(true)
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
  sidebarCollapsed.value = readSidebarCollapsed(window.innerWidth)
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
          type="button"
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
          type="button"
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

    <div class="main-grid" :class="{ 'sidebar-collapsed': sidebarCollapsed }">
      <div class="left-col">
        <!-- Featured Official Study Plans -->
        <section v-if="featuredLists.length > 0" class="featured-section">
          <div class="section-head">
            <span class="section-label">{{ t('problem.featured.heading') }}</span>
            <router-link to="/lists" class="more-link">{{ t('problem.featured.viewAll') }}</router-link>
          </div>
          <div class="featured-grid">
            <StudyListCard
              v-for="lst in featuredLists"
              :key="lst.id"
              :list="lst"
              :show-progress="auth.isLoggedIn"
              @click="router.push(`/lists/${lst.id}`)"
            />
          </div>
        </section>

        <div class="filter-sticky">
          <ProblemFilterBar
            v-model:selected-difficulties="selectedDifficulties"
            v-model:tag-mode="tagMode"
            v-model:selected-status="selectedStatus"
            v-model:favorite-only="favoriteOnly"
            v-model:sort-by="sortBy"
            v-model:query-text="queryText"
            :tags="tags"
            :selected-tags="selectedTags"
            :sort-order="sortOrder"
            :hide-tags="hideTags"
            :is-logged-in="auth.isLoggedIn"
            :picking-random="pickingRandom"
            :has-active-filters="hasActiveFilters"
            :sidebar-collapsed="sidebarCollapsed"
            show-sidebar-toggle
            @toggle-tag="toggleTag"
            @toggle-sort-order="toggleSortOrder"
            @toggle-hide-tags="toggleHideTags"
            @toggle-sidebar="toggleSidebar"
            @apply="applyFilters"
            @clear-all="clearAllFilters"
            @pick-random="pickRandom"
          />
        </div>

        <div class="mobile-filter-bar">
          <el-button
            class="mobile-filter-btn"
            :aria-expanded="filterDrawerOpen"
            :aria-controls="filterDrawerOpen ? 'problem-filter-drawer' : undefined"
            @click="openFilterDrawer"
          >
            <el-icon class="btn-icon"><Filter /></el-icon>
            {{ t('problem.filters.openFilters') }}
            <span v-if="activeFilterCount > 0" class="filter-count tabular-nums">{{ activeFilterCount }}</span>
          </el-button>
        </div>

        <ProblemTable
          v-model:page="page"
          :items="items"
          :loading="loading"
          :load-error="loadError"
          :has-active-filters="hasActiveFilters"
          :hide-tags="hideTags"
          :page-size="pageSize"
          :total="total"
          @open-problem="(id: number) => router.push(`/problems/${id}`)"
          @toggle-tag="toggleTag"
          @toggle-favorite="toggleFavorite"
          @reset-filters="clearAllFilters"
          @retry="fetchProblems"
        />
      </div>

      <div id="problem-sidebar" class="sidebar-col">
        <ProblemSidebar
          :stats="stats"
          :banks="banks"
          :selected-bank="selectedBank"
          :my-lists="myLists"
          :is-logged-in="auth.isLoggedIn"
          @toggle-difficulty="toggleDifficultyQuick"
          @go-unsolved="selectedStatus = 'todo'; applyFilters(true)"
          @go-login="router.push({ path: '/login', query: { redirect: route.fullPath } })"
          @open-create-list="createListVisible = true"
          @open-list="(id: number) => router.push(`/lists/${id}`)"
        />
      </div>
    </div>

    <!-- Mobile Filter Drawer -->
    <ProblemFilterDrawer
      v-model:open="filterDrawerOpen"
      @apply="applyDrawerFilters"
      @clear-all="clearAllFilters"
    >
      <ProblemFilterBar
        v-model:selected-difficulties="selectedDifficulties"
        v-model:tag-mode="tagMode"
        v-model:selected-status="selectedStatus"
        v-model:favorite-only="favoriteOnly"
        v-model:sort-by="sortBy"
        v-model:query-text="queryText"
        variant="drawer"
        :tags="tags"
        :selected-tags="selectedTags"
        :sort-order="sortOrder"
        :hide-tags="hideTags"
        :is-logged-in="auth.isLoggedIn"
        :picking-random="pickingRandom"
        :has-active-filters="hasActiveFilters"
        @toggle-tag="toggleTag"
        @toggle-sort-order="toggleSortOrder"
        @toggle-hide-tags="toggleHideTags"
        @apply="applyFilters"
        @clear-all="clearAllFilters"
        @pick-random="pickRandom"
      />
    </ProblemFilterDrawer>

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
.problemset-page { max-width: 1320px; }
.bank-tabs-bar { display: flex; align-items: center; justify-content: space-between; gap: var(--space-3); margin-bottom: var(--space-4); flex-wrap: wrap; }
.bank-tabs { display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; }
.bank-tab {
  display: inline-flex; align-items: center; gap: var(--space-2); padding: var(--space-2) var(--space-4);
  border-radius: var(--radius-pill); border: 1px solid var(--border-default); background: var(--bg-surface);
  color: var(--text-secondary); font-size: var(--fs-sm); font-weight: var(--fw-medium); cursor: pointer;
  transition: all var(--duration-fast) var(--ease-standard);
}
.bank-tab:hover { color: var(--text-primary); border-color: var(--brand-primary); }
.bank-tab.active { background: var(--brand-primary); border-color: var(--brand-primary); color: var(--text-on-brand); }
.tab-count { font-size: var(--fs-xs); opacity: 0.8; }
.all-lists-link {
  display: inline-flex; align-items: center; gap: var(--space-2); text-decoration: none; font-size: var(--fs-sm);
  font-weight: var(--fw-medium); color: var(--brand-primary); padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-md); background: var(--bg-surface); border: 1px solid var(--border-default);
}
.all-lists-link:hover { background: var(--bg-subtle); }
.main-grid { display: grid; grid-template-columns: minmax(0, 1fr) 290px; gap: var(--space-5); align-items: start; }
.main-grid.sidebar-collapsed { grid-template-columns: minmax(0, 1fr); }
.left-col { display: flex; flex-direction: column; gap: var(--space-4); min-width: 0; }
.sidebar-col { min-width: 0; }
.filter-sticky {
  position: sticky;
  top: var(--nav-height);
  z-index: var(--z-sticky);
  background: var(--bg-canvas);
  padding-block: var(--space-2);
}
.mobile-filter-bar { display: none; }
.mobile-filter-btn { width: 100%; justify-content: center; }
.filter-count {
  margin-left: var(--space-2);
  min-width: 18px;
  height: 18px;
  padding: 0 var(--space-1);
  border-radius: var(--radius-pill);
  background: var(--brand-primary);
  color: var(--text-on-brand);
  font-size: var(--fs-2xs);
  font-weight: var(--fw-semibold);
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.btn-icon { margin-right: var(--space-1); }
@media (min-width: 1024px) {
  .main-grid.sidebar-collapsed .sidebar-col { display: none; }
}
@media (max-width: 1023.98px) { .main-grid { grid-template-columns: 1fr; } }
@media (max-width: 767.98px) {
  .filter-sticky { display: none; }
  .mobile-filter-bar { display: flex; margin-bottom: var(--space-1); }
}
.featured-section { display: flex; flex-direction: column; gap: var(--space-2); }
.section-head { display: flex; align-items: center; justify-content: space-between; }
.section-label { font-size: var(--fs-sm); font-weight: var(--fw-semibold); color: var(--text-secondary); }
.more-link { font-size: var(--fs-xs); color: var(--brand-primary); text-decoration: none; }
.featured-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: var(--space-3); }
</style>
