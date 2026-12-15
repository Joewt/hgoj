<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { api, extractApiError, type ClassRow } from '@/api/client'
import PageHeader from '@/components/ui/PageHeader.vue'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const loading = ref(false)
const classes = ref<ClassRow[]>([])
const code = ref('')
const joining = ref(false)

async function load() {
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/classes')
    classes.value = data ?? []
  } finally {
    loading.value = false
  }
}

async function join() {
  if (!code.value.trim()) return
  joining.value = true
  try {
    const { error } = await api.POST('/api/v1/classes/join', {
      body: { code: code.value.trim() },
    })
    if (error) {
      ElMessage.error(extractApiError(error, 'classes.joinFailed'))
      return
    }
    code.value = ''
    ElMessage.success(t('classes.joined'))
    await load()
  } finally {
    joining.value = false
  }
}

async function joinByToken(token: string) {
  joining.value = true
  try {
    const { data, error } = await api.POST('/api/v1/classes/join/{token}', {
      params: { path: { token } },
      body: { code: '' },
    })
    if (error || !data) {
      ElMessage.error(extractApiError(error, 'classes.joinFailed'))
      await load()
      return
    }
    ElMessage.success(t('classes.joined'))
    void router.replace(`/classes/${data.id}`)
  } finally {
    joining.value = false
  }
}

onMounted(() => {
  const token =
    (typeof route.params.token === 'string' && route.params.token.trim()) ||
    (typeof route.query.token === 'string' && route.query.token.trim()) ||
    ''
  if (token) {
    void joinByToken(token)
  } else {
    void load()
  }
})
</script>

<template>
  <div class="page-container">
    <PageHeader :title="t('classes.myTitle')" :subtitle="t('classes.mySubtitle')" />

    <div class="surface-card join-card">
      <span class="join-label">{{ t('classes.joinTitle') }}</span>
      <el-input v-model="code" :placeholder="t('classes.joinCode')" class="join-input" @keyup.enter="join" />
      <el-button type="primary" :loading="joining" @click="join">{{ t('classes.join') }}</el-button>
    </div>

    <div v-loading="loading" class="class-grid">
      <button
        v-for="row in classes"
        :key="row.id"
        class="surface-card class-card"
        type="button"
        @click="router.push(`/classes/${row.id}`)"
      >
        <div class="class-head">
          <span class="class-name">{{ row.name }}</span>
          <el-tag size="small" effect="plain" class="mono">{{ row.slug }}</el-tag>
        </div>
        <p class="class-desc">{{ row.description || '—' }}</p>
        <div class="class-meta">
          <span>{{ t('classes.members') }}: {{ row.member_count }}</span>
          <span>{{ t('classes.homeworks') }}: {{ row.homework_count }}</span>
          <el-tag size="small" type="info">{{ t(`classes.roles.${row.my_role}`) }}</el-tag>
        </div>
      </button>
    </div>
    <div v-if="!loading && !classes.length" class="empty">{{ t('classes.empty') }}</div>
  </div>
</template>

<style scoped>
.join-card { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-3) var(--space-4); margin-bottom: var(--space-4); flex-wrap: wrap; }
.join-label { font-weight: var(--fw-semibold); }
.join-input { max-width: 260px; }
.class-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: var(--space-3); }
.class-card { text-align: left; cursor: pointer; padding: var(--space-4); border: 1px solid var(--border-default); }
.class-head { display: flex; align-items: center; gap: var(--space-2); }
.class-name { font-size: var(--fs-lg); font-weight: 700; }
.class-desc { color: var(--text-secondary); font-size: var(--fs-sm); margin: var(--space-2) 0; }
.class-meta { display: flex; gap: var(--space-3); font-size: var(--fs-sm); color: var(--text-secondary); align-items: center; }
.empty { text-align: center; padding: var(--space-8) 0; color: var(--text-secondary); }
</style>
