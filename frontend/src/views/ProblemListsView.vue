<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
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

const router = useRouter()
const auth = useAuthStore()

const activeTab = ref<'official' | 'course' | 'personal'>('official')
const loading = ref(false)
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
  const arr: { value: ProblemListKind; label: string }[] = [
    { value: 'personal', label: '个人题单' },
  ]
  if (auth.isTeacherOrAdmin) arr.push({ value: 'course', label: '课程题单' })
  if (auth.isAdmin) arr.push({ value: 'official', label: '官方精选专题' })
  return arr
})

async function fetchLists() {
  loading.value = true
  try {
    if (activeTab.value === 'personal' && !auth.isLoggedIn) {
      lists.value = []
      return
    }
    const { data } = await api.GET('/api/v1/problem-lists', {
      params: {
        query: {
          kind: activeTab.value,
          mine: activeTab.value === 'personal' ? true : undefined,
        },
      },
    })
    if (data) lists.value = data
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
    ElMessage.warning('请输入题单标题')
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
    if (error || !data) throw new Error(extractApiError(error, '创建失败'))
    ElMessage.success('题单创建成功')
    createVisible.value = false
    router.push(`/lists/${data.id}`)
  } catch (err: unknown) {
    ElMessage.error(err instanceof Error ? err.message : '创建失败')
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
    <div class="header-row">
      <div>
        <h1 class="page-title">题单广场</h1>
        <p class="page-subtitle">按精选专题、课程实验或个人复习清单系统化刷题</p>
      </div>
      <el-button v-if="canCreate" type="primary" :icon="Plus" @click="openCreate">
        新建题单
      </el-button>
    </div>

    <div class="tabs-bar">
      <button
        class="tab-pill"
        :class="{ active: activeTab === 'official' }"
        @click="activeTab = 'official'"
      >
        精选专题
      </button>
      <button
        class="tab-pill"
        :class="{ active: activeTab === 'course' }"
        @click="activeTab = 'course'"
      >
        课程题单
      </button>
      <button
        class="tab-pill"
        :class="{ active: activeTab === 'personal' }"
        @click="activeTab = 'personal'"
      >
        我的收藏与题单
      </button>
    </div>

    <div v-loading="loading" class="list-grid-wrap">
      <div v-if="activeTab === 'personal' && !auth.isLoggedIn" class="surface-card empty-card">
        <p>登录后可管理「我的收藏」与自定义刷题清单</p>
        <el-button type="primary" @click="router.push('/login?redirect=/lists')">前往登录</el-button>
      </div>

      <div v-else-if="lists.length === 0 && !loading" class="surface-card empty-card">
        <p>当前分类下暂无题单</p>
      </div>

      <div v-else class="cards-grid">
        <div
          v-for="item in lists"
          :key="item.id"
          class="surface-card list-card"
          :class="`theme-${item.cover_theme}`"
          @click="router.push(`/lists/${item.id}`)"
        >
          <div class="card-head">
            <div class="card-title-row">
              <el-icon v-if="item.is_default_favorite" color="#f59e0b"><StarFilled /></el-icon>
              <el-icon v-else color="var(--brand-primary)"><Collection /></el-icon>
              <h3 class="card-title">{{ item.title }}</h3>
            </div>
            <el-tag v-if="item.visibility === 'private'" size="small" type="info" effect="plain">
              <el-icon style="vertical-align: middle"><Lock /></el-icon> 私有
            </el-tag>
            <el-tag v-else-if="item.is_featured" size="small" type="primary" effect="plain">
              精选
            </el-tag>
            <el-tag v-else size="small" type="success" effect="plain">
              <el-icon style="vertical-align: middle"><Unlock /></el-icon> 公开
            </el-tag>
          </div>

          <p class="card-desc">{{ item.description || '暂无简介' }}</p>

          <div class="card-footer">
            <div class="meta-line tabular-nums">
              <span>共 {{ item.problem_count }} 题</span>
              <span v-if="auth.isLoggedIn">已通过 {{ item.solved_count }}/{{ item.problem_count }}</span>
              <span v-else-if="item.owner_nickname">创建者：{{ item.owner_nickname }}</span>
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

    <el-dialog v-model="createVisible" title="新建题单" width="480px">
      <el-form label-position="top">
        <el-form-item label="题单标题" required>
          <el-input v-model="form.title" maxlength="80" placeholder="例如：动态规划专项练习" />
        </el-form-item>
        <el-form-item label="题单类型">
          <el-select v-model="form.kind" style="width: 100%">
            <el-option
              v-for="k in allowedKinds"
              :key="k.value"
              :label="k.label"
              :value="k.value"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="简介">
          <el-input v-model="form.description" type="textarea" :rows="3" />
        </el-form-item>
        <div class="grid-2">
          <el-form-item label="可见性">
            <el-select v-model="form.visibility" style="width: 100%">
              <el-option label="公开" value="public" />
              <el-option label="仅链接可见" value="unlisted" />
              <el-option label="仅自己可见" value="private" />
            </el-select>
          </el-form-item>
          <el-form-item label="卡片主题色">
            <el-select v-model="form.cover_theme" style="width: 100%">
              <el-option label="科技蓝" value="blue" />
              <el-option label="翠绿" value="emerald" />
              <el-option label="极光紫" value="purple" />
              <el-option label="琥珀橙" value="amber" />
              <el-option label="玫红" value="rose" />
              <el-option label="天青" value="cyan" />
            </el-select>
          </el-form-item>
        </div>
      </el-form>
      <template #footer>
        <el-button @click="createVisible = false">取消</el-button>
        <el-button type="primary" :loading="saving" @click="handleCreate">创建</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.header-row {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 16px;
  margin-bottom: 18px;
}

.page-title {
  margin: 0;
  font-size: 22px;
  font-weight: 700;
}

.page-subtitle {
  margin: 4px 0 0;
  font-size: 13.5px;
  color: var(--text-secondary);
}

.tabs-bar {
  display: flex;
  gap: 8px;
  margin-bottom: 16px;
}

.tab-pill {
  padding: 7px 16px;
  border-radius: 999px;
  border: 1px solid var(--border-default);
  background: var(--bg-surface);
  color: var(--text-secondary);
  font-size: 13.5px;
  font-weight: 500;
  cursor: pointer;
}

.tab-pill.active {
  background: var(--brand-primary);
  border-color: var(--brand-primary);
  color: #fff;
}

.cards-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(290px, 1fr));
  gap: 16px;
}

.list-card {
  padding: 16px;
  cursor: pointer;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  gap: 12px;
  border-top-width: 3px;
  transition: transform 0.15s, border-color 0.15s;
}

.list-card:hover {
  transform: translateY(-2px);
  border-color: var(--brand-primary);
}

.list-card.theme-blue { border-top-color: #2563eb; }
.list-card.theme-emerald { border-top-color: #16a34a; }
.list-card.theme-purple { border-top-color: #7c3aed; }
.list-card.theme-amber { border-top-color: #d97706; }
.list-card.theme-rose { border-top-color: #e11d48; }
.list-card.theme-cyan { border-top-color: #0284c7; }

.card-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 8px;
}

.card-title-row {
  display: flex;
  align-items: center;
  gap: 7px;
}

.card-title {
  margin: 0;
  font-size: 15.5px;
  font-weight: 700;
}

.card-desc {
  margin: 0;
  font-size: 13px;
  color: var(--text-secondary);
  line-height: 1.55;
  min-height: 40px;
}

.meta-line {
  display: flex;
  justify-content: space-between;
  font-size: 12px;
  color: var(--text-secondary);
  margin-bottom: 6px;
}

.bar-track {
  height: 6px;
  border-radius: 999px;
  background: var(--bg-subtle);
  overflow: hidden;
}

.bar-fill {
  height: 100%;
  border-radius: 999px;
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
