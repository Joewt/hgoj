<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import { ElMessage } from 'element-plus'
import { api, extractApiError, type PublicUserProfile } from '@/api/client'
import { useAuthStore } from '@/stores/auth'

const { t } = useI18n()
const route = useRoute()
const auth = useAuthStore()
const loading = ref(true)
const saving = ref(false)
const profile = ref<PublicUserProfile | null>(null)

const targetUserId = computed(() => {
  if (route.params.id) return Number(route.params.id)
  return auth.user?.id ?? 0
})

const isMe = computed(() => auth.user !== null && auth.user.id === targetUserId.value)
const editForm = reactive({ nickname: '', school: '' })

async function loadProfile() {
  if (!targetUserId.value) return
  loading.value = true
  try {
    const { data } = await api.GET('/api/v1/users/{id}', {
      params: { path: { id: targetUserId.value } },
    })
    if (data) {
      profile.value = data
      editForm.nickname = data.nickname
      editForm.school = data.school ?? ''
    }
  } finally {
    loading.value = false
  }
}

async function saveProfile() {
  saving.value = true
  try {
    const { data, error } = await api.PATCH('/api/v1/users/me', {
      body: { nickname: editForm.nickname, school: editForm.school || null },
    })
    if (error || !data) throw new Error(extractApiError(error, 'common.hints.saveFailed'))
    ElMessage.success(t('profile.messages.updated'))
    await auth.fetchMe()
    await loadProfile()
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : t('common.hints.saveFailed'))
  } finally {
    saving.value = false
  }
}

watch(targetUserId, loadProfile)
onMounted(loadProfile)
</script>

<template>
  <div v-loading="loading" class="page-container">
    <template v-if="profile">
      <div class="surface-card profile-card">
        <div class="top-row">
          <div>
            <h1 class="name">{{ profile.nickname }}</h1>
            <p class="meta">
              @{{ profile.username }}
              <span v-if="profile.school"> · {{ profile.school }}</span>
              · <el-tag size="small" effect="plain">{{ t(`common.role.${profile.role}`) }}</el-tag>
            </p>
          </div>
          <div class="stats tabular-nums">
            <div class="stat-box">
              <span class="num ac">{{ profile.solved_problem_ids.length }}</span>
              <span class="lbl">{{ t('profile.stats.solved') }}</span>
            </div>
            <div class="stat-box">
              <span class="num">{{ profile.accepted_submissions }}</span>
              <span class="lbl">{{ t('profile.stats.accepted') }}</span>
            </div>
            <div class="stat-box">
              <span class="num">{{ profile.total_submissions }}</span>
              <span class="lbl">{{ t('profile.stats.total') }}</span>
            </div>
          </div>
        </div>
      </div>

      <div class="surface-card section-card">
        <h2>{{ t('profile.solved.title', { count: profile.solved_problem_ids.length }) }}</h2>
        <div v-if="profile.solved_problem_ids.length === 0" class="empty">{{ t('profile.solved.empty') }}</div>
        <div v-else class="solved-chips">
          <router-link
            v-for="pid in profile.solved_problem_ids"
            :key="pid"
            :to="`/problems/${pid}`"
            class="solved-chip mono"
          >
            #{{ pid }}
          </router-link>
        </div>
      </div>

      <div v-if="isMe" class="surface-card section-card" style="max-width: 520px">
        <h2>{{ t('profile.edit.title') }}</h2>
        <el-form label-position="top" @submit.prevent="saveProfile">
          <el-form-item :label="t('common.fields.nickname')">
            <el-input v-model="editForm.nickname" />
          </el-form-item>
          <el-form-item :label="t('common.fields.school')">
            <el-input v-model="editForm.school" />
          </el-form-item>
          <el-button type="primary" native-type="submit" :loading="saving">{{ t('common.actions.saveChanges') }}</el-button>
        </el-form>
      </div>
    </template>
  </div>
</template>

<style scoped>
.profile-card { padding: 22px; margin-bottom: 18px; }
.top-row { display: flex; justify-content: space-between; align-items: center; gap: 16px; flex-wrap: wrap; }
.name { margin: 0; font-size: 22px; font-weight: 700; }
.meta { margin: 6px 0 0; font-size: 13.5px; color: var(--text-secondary); display: flex; align-items: center; gap: 6px; }
.stats { display: flex; gap: 24px; }
.stat-box { display: flex; flex-direction: column; align-items: center; }
.stat-box .num { font-size: 22px; font-weight: 700; }
.stat-box .num.ac { color: var(--verdict-ac); }
.stat-box .lbl { font-size: 12px; color: var(--text-secondary); }
.section-card { padding: 20px; margin-bottom: 18px; }
.section-card h2 { margin: 0 0 12px; font-size: 16px; font-weight: 700; }
.solved-chips { display: flex; flex-wrap: wrap; gap: 8px; }
.solved-chip {
  text-decoration: none;
  padding: 4px 10px;
  border-radius: 6px;
  background: var(--verdict-ac-bg);
  color: var(--verdict-ac);
  font-size: 13px;
  font-weight: 600;
}
.empty { font-size: 13.5px; color: var(--text-secondary); }
</style>
