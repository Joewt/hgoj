<script setup lang="ts">
import { reactive, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { ElMessage } from 'element-plus'
import { api, extractApiError } from '@/api/client'

const { t } = useI18n()

const submitting = ref(false)
const form = reactive({
  scope: 'submission',
  id: '',
})

async function handleRejudge() {
  const numId = Number(form.id)
  if (!Number.isInteger(numId) || numId <= 0) {
    ElMessage.warning(t('adminRejudge.hints.invalidId'))
    return
  }
  submitting.value = true
  try {
    const { data, error } = await api.POST('/api/v1/admin/rejudge', {
      body: { scope: form.scope, id: numId },
    })
    if (error || !data) throw new Error(extractApiError(error, 'adminRejudge.hints.requestFailed'))
    ElMessage.success(t('adminRejudge.hints.success', { count: data.requeued_count }))
  } catch (e: unknown) {
    ElMessage.error(extractApiError(e, 'adminRejudge.hints.failed'))
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <div>
    <h1 class="title">{{ t('adminRejudge.title') }}</h1>
    <p class="sub">{{ t('adminRejudge.subtitle') }}</p>

    <div class="surface-card panel">
      <el-form label-position="top" @submit.prevent="handleRejudge">
        <el-form-item :label="t('adminRejudge.form.scope')">
          <el-radio-group v-model="form.scope">
            <el-radio-button value="submission">
              {{ t('adminRejudge.scope.submission') }}
            </el-radio-button>
            <el-radio-button value="problem">
              {{ t('adminRejudge.scope.problem') }}
            </el-radio-button>
            <el-radio-button value="contest">
              {{ t('adminRejudge.scope.contest') }}
            </el-radio-button>
          </el-radio-group>
        </el-form-item>

        <el-form-item :label="t('adminRejudge.form.targetId')">
          <el-input
            v-model="form.id"
            :placeholder="t('adminRejudge.form.targetIdPlaceholder')"
            style="max-width: 320px"
          />
        </el-form-item>

        <el-button type="primary" native-type="submit" :loading="submitting">
          {{ t('adminRejudge.actions.submit') }}
        </el-button>
      </el-form>
    </div>
  </div>
</template>

<style scoped>
.title { margin: 0; font-size: 20px; font-weight: 700; }
.sub { margin: 4px 0 18px; font-size: 13px; color: var(--text-secondary); }
.panel { padding: 20px; max-width: 560px; }
</style>
