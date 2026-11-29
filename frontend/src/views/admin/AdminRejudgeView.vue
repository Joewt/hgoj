<script setup lang="ts">
import { reactive, ref } from 'vue'
import { ElMessage } from 'element-plus'
import { api, extractApiError } from '@/api/client'

const submitting = ref(false)
const form = reactive({
  scope: 'submission',
  id: '',
})

async function handleRejudge() {
  const numId = Number(form.id)
  if (!Number.isInteger(numId) || numId <= 0) {
    ElMessage.warning('请输入有效的正整数 ID')
    return
  }
  submitting.value = true
  try {
    const { data, error } = await api.POST('/api/v1/admin/rejudge', {
      body: { scope: form.scope, id: numId },
    })
    if (error || !data) throw new Error(extractApiError(error, '重判请求失败'))
    ElMessage.success(`已将 ${data.requeued_count} 条提交重新加入判题队列`)
  } catch (e: unknown) {
    ElMessage.error(e instanceof Error ? e.message : '重判失败')
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <div>
    <h1 class="title">批量重判</h1>
    <p class="sub">按单条提交、题目或比赛将记录重置为 queued 重新判题</p>

    <div class="surface-card panel">
      <el-form label-position="top" @submit.prevent="handleRejudge">
        <el-form-item label="重判范围">
          <el-radio-group v-model="form.scope">
            <el-radio-button value="submission">单条提交</el-radio-button>
            <el-radio-button value="problem">整道题目</el-radio-button>
            <el-radio-button value="contest">整场比赛</el-radio-button>
          </el-radio-group>
        </el-form-item>

        <el-form-item label="目标 ID">
          <el-input v-model="form.id" placeholder="输入提交 ID / 题目 ID / 比赛 ID" style="max-width: 320px" />
        </el-form-item>

        <el-button type="primary" native-type="submit" :loading="submitting">立即重判</el-button>
      </el-form>
    </div>
  </div>
</template>

<style scoped>
.title { margin: 0; font-size: 20px; font-weight: 700; }
.sub { margin: 4px 0 18px; font-size: 13px; color: var(--text-secondary); }
.panel { padding: 20px; max-width: 560px; }
</style>
